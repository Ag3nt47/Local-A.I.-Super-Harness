//! Numbered places in a row, each with an owner and possibly an item,
//! from clues about left and right, neighbours, ends and numbers.

use super::text::{self, group, Sentence};
use super::world::{self, Clue, Span, Who};

// Any way a clue points at one place in the row. The row's own noun has
// been replaced by "slot" before these patterns are used.
macro_rules! spot {
    () => {
        concat!(
            r"(@\d's slot|@\d's|@\d|slot \d|the [a-z]+ slot|#1\.\d|(?:her|his|their|its) slot|she|he|they|it",
            r"|the slot (?:holding|with|containing|that holds|that has|that contains) #1\.\d)"
        )
    };
}

/// A place given by who or what is there, or by its number from zero.
#[derive(Clone, Copy)]
enum Spot {
    Of(Who),
    Fixed(usize),
}

struct Row {
    n: usize,
    items: bool,
}

pub(super) fn solve(sentences: &[Sentence]) -> Option<String> {
    let (first, rest) = sentences.split_first()?;
    let lower = first.text.to_ascii_lowercase();
    let caps = re!(
        r"^(\w+) ([a-z]+) (?:in a row |in a line |side by side |standing in a row )?",
        r"are numbered 1 to (\d) from left to right$"
    )
    .captures(&lower)?;
    let n = text::count(group(&caps, 1))?;
    let plural = group(&caps, 2);
    let noun = match plural.strip_suffix("es") {
        Some(stem)
            if ["x", "ch", "sh", "ss"]
                .iter()
                .any(|end| stem.ends_with(end)) =>
        {
            stem
        }
        _ => plural.strip_suffix('s')?,
    };
    if text::count(group(&caps, 3)) != Some(n) || !(2..=8).contains(&n) || noun.len() < 2 {
        return None;
    }
    let slotted = |line: &str| swap(&swap(line, plural, "slots"), noun, "slot");

    // Who uses the row, and what the places hold.
    let (owners, rest) = rest.split_first()?;
    let caps = re!(
        "^",
        names!(),
        " (?:each )?(?:have|own|use|rent|get) ([a-z].*)$"
    )
    .captures(owners.text)?;
    let people = text::names(group(&caps, 1))?;
    let shape = slotted(group(&caps, 2));
    let caps =
        re!("^(?:one|a) slot each(?:,? and each slot ((?:holds|contains|has|stores|hides) .+))?$")
            .captures(&shape)?;
    let holds = |said: &str| {
        let caps = re!(
            "^(?:holds|contains|has|stores|hides) (?:one |a |exactly one |a single )(?:different )?[a-z]+(?:: | - | from )(.+)$"
        )
        .captures(said)?;
        text::options(caps.get(1)?.as_str(), &["a ", "an ", "the ", "some "])
    };
    let (items, rest) = match (caps.get(1), rest.first()) {
        (Some(said), _) => (Some(holds(said.as_str())?), rest),
        (None, Some(next)) => {
            match slotted(&next.text.to_ascii_lowercase()).strip_prefix("each slot ") {
                Some(said) => (Some(holds(said)?), rest.get(1..)?),
                None => (None, rest),
            }
        }
        (None, None) => return None,
    };
    if people.len() != n || items.as_ref().is_some_and(|list| list.len() != n) {
        return None;
    }
    let row = Row {
        n,
        items: items.is_some(),
    };
    let values = [Vec::new(), items.unwrap_or_default()];
    let canon = |s: &Sentence| slotted(&text::canon(s.text, &people, &values));
    let read = |clause: &str, subject: Option<Who>| row.clause(clause, subject);

    let mut clues = Vec::new();
    for sentence in rest.iter().take_while(|s| !s.ask) {
        match text::compound(&canon(sentence), None, 4, &read) {
            Some(clue) => clues.push(clue),
            None => break,
        }
    }
    let ask: Vec<String> = rest.get(clues.len()..)?.iter().map(canon).collect();
    let asks: Vec<&str> = ask.iter().map(String::as_str).collect();
    if clues.is_empty() {
        return None;
    }
    let cats = if row.items { 2 } else { 1 };
    let name = |at: usize| people.get(at).map(String::as_str);
    match asks.as_slice() {
        [question, reply] if text::name_only(reply) => {
            let caps =
                re!(r"^who (?:has|owns|holds|uses|gets) (#1\.\d|slot \d)$").captures(question)?;
            let spot = row.spot(group(&caps, 1), None)?;
            let who = world::decide(n, cats, &clues, |w| match spot {
                Spot::Of(who) => w.person(who),
                Spot::Fixed(at) => w.holder(0, at),
            })?;
            name(who).map(str::to_string)
        }
        [question, reply] if text::digits_only(reply) => {
            let caps = re!(
                r"^which slot (?:is (@\d)'s|does (@\d) (?:have|own|use|get)|(?:holds|contains|has|stores) (#1\.\d))$"
            )
            .captures(question)?;
            let token = (1..=3).find_map(|at| caps.get(at))?.as_str();
            let Spot::Of(who) = row.spot(token, None)? else {
                return None;
            };
            let at = world::decide(n, cats, &clues, |w| w.value(0, w.person(who)?))?;
            Some((at + 1).to_string())
        }
        [question @ .., reply] if question.len() <= 1 => {
            let fine = question
                .first()
                .is_none_or(|q| re!("^who (?:has|owns|uses|gets) which slot$").is_match(q));
            let (stated, order) = text::array_reply(reply)?;
            let caps = re!(
                r"^,? (?:(?:in slot order|in order of slot number|by slot number|from left to right)",
                r"(?:,? (?:from )?(?:slot )?1 to (?:slot )?(\d))?|from slot 1 to slot (\d))$"
            )
            .captures(order)?;
            let end = caps.get(1).or(caps.get(2)).map(|m| text::count(m.as_str()));
            if !fine || stated.is_some_and(|s| s != n) || end.is_some_and(|e| e != Some(n)) {
                return None;
            }
            let order = world::decide(n, cats, &clues, |w| {
                (0..n).map(|at| w.holder(0, at)).collect::<Option<Vec<_>>>()
            })?;
            text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
        }
        _ => None,
    }
}

// Replaces one whole word by another.
fn swap(line: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    let mut inside = false;
    while let Some(first) = rest.chars().next() {
        let whole = rest
            .strip_prefix(from)
            .filter(|tail| !inside && !tail.starts_with(|c: char| c.is_ascii_alphanumeric()));
        match whole {
            Some(tail) => {
                out.push_str(to);
                rest = tail;
                inside = true;
            }
            None => {
                out.push(first);
                rest = rest.get(first.len_utf8()..).unwrap_or("");
                inside = first.is_ascii_alphanumeric();
            }
        }
    }
    out
}

impl Row {
    fn spot(&self, said: &str, subject: Option<Who>) -> Option<Spot> {
        let digit = |after: &str| {
            let at = said.find(after)? + after.len();
            text::digit(said.get(at..at + 1)?)
        };
        if said.starts_with('@') {
            return digit("@")
                .filter(|p| *p < self.n)
                .map(|p| Spot::Of(Who::Person(p)));
        }
        if said.contains('#') {
            return digit("#1.")
                .filter(|v| self.items && *v < self.n)
                .map(|v| Spot::Of(Who::Holder(1, v)));
        }
        if said.starts_with("slot ") {
            return digit("slot ")
                .filter(|k| (1..=self.n).contains(k))
                .map(|k| Spot::Fixed(k - 1));
        }
        // "the third slot", "the last slot", "the middle slot"
        if let Some(word) = said
            .strip_prefix("the ")
            .and_then(|s| s.strip_suffix(" slot"))
            .filter(|w| !w.contains(' '))
        {
            return match word {
                "last" | "rightmost" => self.n.checked_sub(1),
                "leftmost" => Some(0),
                "middle" => (self.n % 2 == 1).then_some(self.n / 2),
                _ => text::ordinal(word).filter(|k| *k <= self.n).map(|k| k - 1),
            }
            .map(Spot::Fixed);
        }
        subject.map(Spot::Of)
    }

    // A condition on how far the first place is to the right of the second.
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

    fn clause(&self, clause: &str, subject: Option<Who>) -> Option<(Clue, Option<Who>)> {
        let n = i32::try_from(self.n).ok()?;
        let spot = |caps: &regex::Captures, at: usize| self.spot(group(caps, at), subject);
        let carried = |spot: Spot| match spot {
            Spot::Of(who) => Some(who),
            Spot::Fixed(_) => subject,
        };
        let done =
            |clue: Clue, first: Spot, negated: bool| Some((clue.when(negated), carried(first)));
        let bounds = |how: &str, word: &str| {
            let k = i32::try_from(text::count(word)?).ok()? + 1;
            Some(match how {
                "exactly" => (k, k),
                "at least" => (k, n),
                "at most" => (1, k),
                _ => return None,
            })
        };

        if let Some(caps) = re!(
            "^",
            spot!(),
            " (?:is|sits|stands|lies) (not )?(?:in (?:a|the) slot )?(immediately |directly |just |right |somewhere )?",
            "to the (left|right) of ",
            spot!(),
            "(?:, with (at least|exactly|at most) ([a-z0-9]+) slots? between them)?$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 1)?, spot(&caps, 5)?);
            // A bare "to the left of" could mean "just left of" or
            // "anywhere left of", so it needs one of the two said outright.
            let (lo, hi) = match (group(&caps, 3), caps.get(6)) {
                ("somewhere ", None) => (1, n),
                ("" | "somewhere ", Some(how)) => bounds(how.as_str(), group(&caps, 7))?,
                ("", None) | (_, Some(_)) => return None,
                (_, None) => (1, 1),
            };
            let (right, left) = if group(&caps, 4) == "right" { (a, b) } else { (b, a) };
            return done(self.gap(right, left, lo, hi, Span::Signed)?, a, caps.get(2).is_some());
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            " (?:is|sits|stands|lies) (not )?(?:in (?:a|the) slot )?(?:immediately |directly |right )?",
            "(?:next to|beside|adjacent to) ",
            spot!(),
            "$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 1)?, spot(&caps, 3)?);
            return done(self.gap(a, b, 1, 1, Span::Apart)?, a, caps.get(2).is_some());
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            " is (not )?(?:at (one end|either end|an end|one of the ends|the left end|the right end",
            "|the left-hand end|the right-hand end|the far left|the far right)|in (the middle))(?: of the row)?$"
        )
        .captures(clause)
        {
            let (left, right) = (1u32, 1u32 << (self.n - 1));
            let set = match (group(&caps, 3), group(&caps, 4)) {
                (_, "the middle") => (self.n % 2 == 1).then_some(1 << (self.n / 2))?,
                (end, _) if end.contains("left") => left,
                (end, _) if end.contains("right") => right,
                _ => left | right,
            };
            let Spot::Of(who) = spot(&caps, 1)? else {
                return None;
            };
            return done(Clue::At(who, set), Spot::Of(who), caps.get(2).is_some());
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            "(?: number is (not )?| is (not )?in an? | has an? )(even|odd)(?:-numbered slot|-numbered| slot number| slot)?$"
        )
        .captures(clause)
        {
            let Spot::Of(who) = spot(&caps, 1)? else {
                return None;
            };
            // Place 0 carries the number 1, so the even numbers sit on odd bits.
            let even = (0..self.n).filter(|at| at % 2 == 1).fold(0u32, |set, at| set | 1 << at);
            let all = (1u32 << self.n) - 1;
            let set = if group(&caps, 4) == "even" { even } else { all & !even };
            let negated = caps.get(2).is_some() || caps.get(3).is_some();
            return done(Clue::At(who, set), Spot::Of(who), negated);
        }
        if let Some(caps) = re!(
            "^",
            spot!(),
            "(?: is in a | number is )(lower|smaller|higher|larger|greater)(?:-numbered slot)? than ",
            spot!(),
            "(?: number)?$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 1)?, spot(&caps, 3)?);
            let low = matches!(group(&caps, 2), "lower" | "smaller");
            let (right, left) = if low { (b, a) } else { (a, b) };
            return done(self.gap(right, left, 1, n, Span::Signed)?, a, false);
        }
        if let Some(caps) = re!(
            "^(?:there (?:is|are) )?(exactly|at least|at most) ([a-z0-9]+) slots? (?:is |are |lies? |stands? )?between ",
            spot!(),
            " and ",
            spot!(),
            "$"
        )
        .captures(clause)
        {
            let (a, b) = (spot(&caps, 3)?, spot(&caps, 4)?);
            let (lo, hi) = bounds(group(&caps, 1), group(&caps, 2))?;
            return done(self.gap(a, b, lo, hi, Span::Apart)?, a, false);
        }
        // What is in a place, whose it is, or which number it has.
        let caps = re!(
            "^",
            spot!(),
            " (?:(is in|is|has|holds|contains|owns|stores|uses)",
            "|(is not in|is not|does not have|doesn't have|does not hold|does not contain|does not own)) ",
            "(neither )?",
            spot!(),
            "(?: (or|nor) ",
            spot!(),
            ")?$"
        )
        .captures(clause)?;
        let a = spot(&caps, 1)?;
        let first = self.same(a, spot(&caps, 5)?)?;
        let second = match caps.get(7) {
            Some(_) => Some(self.same(a, spot(&caps, 7)?)?),
            None => None,
        };
        let negated = caps.get(3).is_some();
        let clue = match (group(&caps, 4), group(&caps, 6), second) {
            ("", "", None) => first.when(negated),
            ("", "or", Some(second)) => Clue::Any(vec![first, second]).when(negated),
            ("neither ", "nor", Some(second)) if !negated => {
                Clue::All(vec![first.not(), second.not()])
            }
            _ => return None,
        };
        done(clue, a, false)
    }
}
