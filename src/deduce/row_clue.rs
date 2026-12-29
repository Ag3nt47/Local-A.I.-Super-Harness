//! The clue forms of the row puzzle: one clause in, one clue out.

use super::row::{Row, Spot};
use super::text::{self, group};
use super::world::{Clue, Span, Who};

macro_rules! spot {
    () => {
        r"(@\d|#1\.\d|=\d|it)"
    };
}

impl Row {
    pub(super) fn spot(&self, said: &str, subject: Option<Who>) -> Option<Spot> {
        let digit = |from: usize| said.get(from..).and_then(text::digit);
        match said.as_bytes().first()? {
            b'@' => digit(1)
                .filter(|p| *p < self.n)
                .map(|p| Spot::Of(Who::Person(p))),
            b'#' => digit(3)
                .filter(|v| self.items && *v < self.n)
                .map(|v| Spot::Of(Who::Holder(1, v))),
            b'=' => digit(1)
                .filter(|k| (1..=self.n).contains(k))
                .map(|k| Spot::Fixed(k - 1)),
            _ => subject.map(Spot::Of),
        }
    }

    // A condition on how far the first place is to the high side of the second.
    fn gap(&self, a: Spot, b: Spot, lo: i32, hi: i32, span: Span) -> Option<Clue> {
        let fits = |a: usize, b: usize| {
            let gap = i32::try_from(a).unwrap_or(0) - i32::try_from(b).unwrap_or(0);
            let gap = if matches!(span, Span::Apart) {
                gap.abs()
            } else {
                gap
            };
            (lo..=hi).contains(&gap)
        };
        let set = |fits: &dyn Fn(usize) -> bool| {
            (0..self.n)
                .filter(|at| fits(*at))
                .fold(0, |set, at| set | 1 << at)
        };
        match (a, b) {
            (Spot::Of(a), Spot::Of(b)) => Some(Clue::Gap { a, b, lo, hi, span }),
            (Spot::Of(a), Spot::Fixed(b)) => Some(Clue::At(a, set(&|at| fits(at, b)))),
            (Spot::Fixed(a), Spot::Of(b)) => Some(Clue::At(b, set(&|at| fits(a, at)))),
            (Spot::Fixed(_), Spot::Fixed(_)) => None,
        }
    }

    // Two descriptions of one place. They must be of different kinds:
    // an owner, an item or a number.
    fn same(&self, a: Spot, b: Spot) -> Option<Clue> {
        let kind = |spot: Spot| match spot {
            Spot::Of(Who::Person(_)) => 0,
            Spot::Of(Who::Holder(..)) => 1,
            Spot::Fixed(_) => 2,
        };
        if kind(a) == kind(b) {
            return None;
        }
        match (a, b) {
            (Spot::Of(a), Spot::Of(b)) => Some(Clue::Same(a, b)),
            (Spot::Of(who), Spot::Fixed(at)) | (Spot::Fixed(at), Spot::Of(who)) => {
                Some(Clue::At(who, 1 << at))
            }
            _ => None,
        }
    }

    pub(super) fn clause(&self, clause: &str, subject: Option<Who>) -> Option<(Clue, Option<Who>)> {
        let n = i32::try_from(self.n).ok()?;
        let spot = |caps: &regex::Captures, at: usize| self.spot(group(caps, at), subject);
        let number = |caps: &regex::Captures, at: usize| {
            text::count(group(caps, at)).and_then(|k| i32::try_from(k).ok())
        };
        let carried = |spot: Spot| match spot {
            Spot::Of(who) => Some(who),
            Spot::Fixed(_) => subject,
        };
        let done =
            |clue: Clue, first: Spot, negated: bool| Some((clue.when(negated), carried(first)));
        // How many places lie between two: "exactly two" means three apart.
        let bounds = |how: &str, k: i32| match how {
            ">=" => (k + 1, n),
            "<=" => (1, k + 1),
            _ => (k + 1, k + 1),
        };
        // A clause that goes on about the same place may leave it out.
        let headless = !re!("^(?:", spot!(), r"|sum|num|\d|=|>=|<=) ").is_match(clause);
        let with_it = format!("it {clause}");
        let clause = if headless && subject.is_some() {
            with_it.as_str()
        } else {
            clause
        };

        if let Some(caps) = re!(
            "^",
            spot!(),
            " (not )?(adj |some )?(?:slot )?(lo|hi) ",
            spot!(),
            r"(?: , (?:& )?(?:(=|>=|<=) )?(\d) slot btw(?: them)?| , (?:& )?(?:it|them|2) (not beside)(?: eo)?)?$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 1)?, spot(&caps, 5)?);
            // "Somewhere left of B, and they are not neighbours."
            let wide = caps.get(8).is_some();
            if wide && group(&caps, 3) != "some " {
                return None;
            }
            // A bare "to the left of" could mean "just left of" or
            // "anywhere left of", so it needs one of the two said outright.
            let (lo, hi) = match (group(&caps, 3), caps.get(7)) {
                ("some ", None) if wide => (2, n),
                ("some ", None) => (1, n),
                ("" | "some ", Some(_)) => bounds(group(&caps, 6), number(&caps, 7)?),
                ("", None) | (_, Some(_)) => return None,
                (_, None) => (1, 1),
            };
            let (high, low) = if group(&caps, 4) == "hi" {
                (a, b)
            } else {
                (b, a)
            };
            return done(
                self.gap(high, low, lo, hi, Span::Signed)?,
                a,
                caps.get(2).is_some(),
            );
        }
        // "three places to the left of".
        if let Some(caps) = re!(
            "^",
            spot!(),
            r" (not )?(?:(=|>=|<=) )?(\d)(?: slot)? (lo|hi) ",
            spot!(),
            "$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 1)?, spot(&caps, 6)?);
            let k = number(&caps, 4)?;
            let (lo, hi) = match group(&caps, 3) {
                ">=" => (k, n),
                "<=" => (1, k),
                _ => (k, k),
            };
            let (high, low) = if group(&caps, 5) == "hi" {
                (a, b)
            } else {
                (b, a)
            };
            return done(
                self.gap(high, low, lo, hi, Span::Signed)?,
                a,
                caps.get(2).is_some(),
            );
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            "(?: &)? (not )?(?:adj )?beside ",
            spot!(),
            "$|^",
            spot!(),
            " & ",
            spot!(),
            "(?: slot)? (not )?(?:adj )?beside(?: eo| slot)*$"
        )
        .captures(clause)
        {
            let (first, second) = if caps.get(1).is_some() {
                (1, 3)
            } else {
                (4, 5)
            };
            let (a, b) = (spot(&caps, first)?, spot(&caps, second)?);
            let negated = caps.get(2).is_some() || caps.get(6).is_some();
            return done(self.gap(a, b, 1, 1, Span::Apart)?, a, negated);
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            " (not )?(?:1 |either )?(?:(?:far )?(lo |hi )?end|far (lo|hi)|(mid))(?: slot| 1)?$"
        )
        .captures(clause)
        {
            let (left, right) = (1u32, 1u32 << (self.n - 1));
            let side = caps.get(3).or(caps.get(4)).map(|m| m.as_str().trim());
            let set = match (side, caps.get(5)) {
                (_, Some(_)) => (self.n % 2 == 1).then_some(1 << (self.n / 2))?,
                (Some("lo"), _) => left,
                (Some(_), _) => right,
                (None, _) => left | right,
            };
            let Spot::Of(who) = spot(&caps, 1)? else {
                return None;
            };
            return done(Clue::At(who, set), Spot::Of(who), caps.get(2).is_some());
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            "(?: num| slot)* (not )?(even|odd)(?: num| slot)*$"
        )
        .captures(clause)
        {
            let Spot::Of(who) = spot(&caps, 1)? else {
                return None;
            };
            // Place 0 carries the number 1, so the even numbers sit on odd bits.
            let even = (0..self.n)
                .filter(|at| at % 2 == 1)
                .fold(0u32, |set, at| set | 1 << at);
            let all = (1u32 << self.n) - 1;
            let set = if group(&caps, 3) == "even" {
                even
            } else {
                all & !even
            };
            return done(Clue::At(who, set), Spot::Of(who), caps.get(2).is_some());
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            "(?: num| slot)* (not )?(?:some )?(more|less)(?: num| slot)* ",
            spot!(),
            "$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 1)?, spot(&caps, 4)?);
            let (high, low) = if group(&caps, 3) == "more" {
                (a, b)
            } else {
                (b, a)
            };
            return done(
                self.gap(high, low, 1, n, Span::Signed)?,
                a,
                caps.get(2).is_some(),
            );
        }
        // "exactly two places between A and B", said either way round.
        let between = re!(
            r"^(?:(=|>=|<=) )?(\d) slot btw ",
            spot!(),
            // "Two places separate A from B."
            " (?:& )?",
            spot!(),
            "$"
        )
        .captures(clause)
        .map(|caps| (caps, [1, 2, 3, 4]))
        .or_else(|| {
            re!(
                "^",
                spot!(),
                " & ",
                spot!(),
                r" (?:btw )?(?:(=|>=|<=) )?(\d) slot(?: btw(?: them)?)?$"
            )
            .captures(clause)
            .filter(|_| clause.contains("btw"))
            .map(|caps| (caps, [3, 4, 1, 2]))
        });
        if let Some((caps, [how, k, a, b])) = between {
            let (a, b) = (spot(&caps, a)?, spot(&caps, b)?);
            let (lo, hi) = bounds(group(&caps, how), number(&caps, k)?);
            return done(self.gap(a, b, lo, hi, Span::Apart)?, a, false);
        }
        // One number so many more or less than another, or than a figure.
        if let Some(caps) = re!(
            "^",
            spot!(),
            r"(?: num| slot)* (not )?(?:(\d) (more|less)(?: num| slot)* ",
            spot!(),
            r"|(>=|<=|more|less) =?(\d))$"
        )
        .captures(clause)
        {
            let a = spot(&caps, 1)?;
            let negated = caps.get(2).is_some();
            if let Some(k) = caps.get(3).and_then(|m| text::count(m.as_str())) {
                let k = i32::try_from(k).ok()?;
                let b = spot(&caps, 5)?;
                let (high, low) = if group(&caps, 4) == "more" {
                    (a, b)
                } else {
                    (b, a)
                };
                return done(self.gap(high, low, k, k, Span::Signed)?, a, negated);
            }
            let (Spot::Of(who), Some(k)) = (a, text::count(group(&caps, 7))) else {
                return None;
            };
            // Place 0 carries the number 1.
            let fits = |number: usize| match group(&caps, 6) {
                ">=" => number >= k,
                "<=" => number <= k,
                "more" => number > k,
                _ => number < k,
            };
            let set = (0..self.n)
                .filter(|at| fits(at + 1))
                .fold(0u32, |set, at| set | 1 << at);
            return done(Clue::At(who, set), a, negated);
        }
        // Somewhere between two others, or right between them.
        if let Some(caps) = re!(
            "^",
            spot!(),
            " (some|adj) btw ",
            spot!(),
            " & ",
            spot!(),
            "$"
        )
        .captures(clause)
        {
            let (a, b, c) = (spot(&caps, 1)?, spot(&caps, 3)?, spot(&caps, 4)?);
            let clue = if group(&caps, 2) == "adj" {
                let first = self.gap(a, b, 1, 1, Span::Apart)?;
                Clue::All(vec![first, self.gap(a, c, 1, 1, Span::Apart)?])
            } else {
                let up = [
                    self.gap(a, b, 1, n, Span::Signed)?,
                    self.gap(c, a, 1, n, Span::Signed)?,
                ];
                let down = [
                    self.gap(b, a, 1, n, Span::Signed)?,
                    self.gap(a, c, 1, n, Span::Signed)?,
                ];
                Clue::Any(vec![Clue::All(up.into()), Clue::All(down.into())])
            };
            return done(clue, a, false);
        }
        // Arithmetic on two numbers: a stated sum or difference.
        if let Some(caps) = re!(
            "^(sum )?(?:num )?",
            spot!(),
            "(?: num)? (?:&|(plus)) ",
            spot!(),
            r"(?: num| slot)*(?: (sum|diffby|apart))? =?(\d\d?)(?: slot)?( apart)?$"
        )
        .captures(clause)
        {
            let (Spot::Of(a), Spot::Of(b)) = (spot(&caps, 2)?, spot(&caps, 4)?) else {
                return None;
            };
            let k = number(&caps, 6)?;
            let said = [
                caps.get(1).is_some(),
                caps.get(3).is_some(),
                group(&caps, 5) == "sum",
            ];
            let summed = said.iter().filter(|said| **said).count() == 1;
            let apart = matches!(group(&caps, 5), "diffby" | "apart") != caps.get(7).is_some();
            let clue = match (summed, apart, caps.get(1).or(caps.get(3))) {
                (true, false, _) => Clue::Sum {
                    a,
                    b,
                    ka: 1,
                    kb: 1,
                    lo: k,
                    hi: k,
                },
                (false, true, None) => Clue::Gap {
                    a,
                    b,
                    lo: k,
                    hi: k,
                    span: Span::Apart,
                },
                _ => return None,
            };
            return Some((clue, Some(a)));
        }
        // "the third slot", "the last slot".
        if let Some(caps) =
            re!("^", spot!(), r" (not )?(?:o(\d)|(last))(?: slot)?$").captures(clause)
        {
            let at = match caps.get(3) {
                Some(k) => text::digit(k.as_str()).filter(|k| (1..=self.n).contains(k))? - 1,
                None => self.n - 1,
            };
            let a = spot(&caps, 1)?;
            return done(self.same(a, Spot::Fixed(at))?, a, caps.get(2).is_some());
        }
        // What is in a place, whose it is, or which number it has.
        let caps = re!(
            "^",
            spot!(),
            " (not )?(neither |either )?",
            spot!(),
            "(?: (or|nor) ",
            spot!(),
            ")?$"
        )
        .captures(clause)?;
        let a = spot(&caps, 1)?;
        let first = self.same(a, spot(&caps, 4)?)?;
        let second = match caps.get(6) {
            Some(_) => Some(self.same(a, spot(&caps, 6)?)?),
            None => None,
        };
        let negated = caps.get(2).is_some();
        let clue = match (group(&caps, 3), group(&caps, 5), second) {
            ("", "", None) => first.when(negated),
            ("" | "either ", "or", Some(second)) => Clue::Any(vec![first, second]).when(negated),
            ("neither ", "nor", Some(second)) if !negated => {
                Clue::All(vec![first.not(), second.not()])
            }
            _ => return None,
        };
        done(clue, a, false)
    }
}
