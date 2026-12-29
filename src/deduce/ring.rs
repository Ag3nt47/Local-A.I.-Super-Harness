//! Seating round a circular table: who sits where from clues about
//! neighbours, opposite seats and clockwise order.

use super::text::{self, group, Sentence};
use super::world::{self, Clue, Span, Who};

macro_rules! sits {
    () => {
        "(?:sits|is seated|is sitting|is|sat|was)"
    };
}

macro_rules! turn {
    () => {
        "(clockwise|anticlockwise|anti-clockwise|counterclockwise|counter-clockwise)"
    };
}

pub(super) fn solve(sentences: &[Sentence]) -> Option<String> {
    let (first, rest) = sentences.split_first()?;
    let caps = re!(
        r"^(\w+) [a-z]+(?: [a-z]+)?(?:",
        aside!(),
        ")? (?:sit|are seated|are sitting|sat) ",
        r"(?:(?:in|at|on) (\w+) evenly spaced (?:seats|chairs|places) |at equal intervals |evenly spaced )?",
        "(?:round|around|at) a (?:circular|round) table",
        "(?:, all facing (?:the )?(?:cent(?:re|er)|inwards?|middle))?$"
    )
    .captures(first.text)?;
    let n = text::count(&group(&caps, 1).to_ascii_lowercase())?;
    let seats = caps.get(3).map(|m| text::count(m.as_str()));
    let people = match caps.get(2) {
        Some(list) => text::names(list.as_str())?,
        None => text::gather_names(rest),
    };
    if people.len() != n || !(3..=8).contains(&n) || seats.is_some_and(|s| s != Some(n)) {
        return None;
    }
    let read = |clause: &str, subject: Option<usize>| clause_of(clause, subject, n);
    // Turning the whole table changes nothing, so the first person is pinned.
    let mut clues = vec![Clue::At(Who::Person(0), 1)];
    for sentence in rest.iter().take_while(|s| !s.ask) {
        let line = text::canon(sentence.text, &people, &[]);
        match text::compound(&line, None, 4, &read) {
            Some(clue) => clues.push(clue),
            None => break,
        }
    }
    let ask: Vec<String> = rest
        .get(clues.len() - 1..)?
        .iter()
        .map(|s| text::canon(s.text, &people, &[]))
        .collect();
    let asks: Vec<&str> = ask.iter().map(String::as_str).collect();
    if clues.len() < 2 {
        return None;
    }
    let name = |at: usize| people.get(at).map(String::as_str);
    // The person `steps` seats clockwise from `from`.
    let seat =
        |w: &world::World, from: usize, steps: usize| w.holder(0, (w.value(0, from)? + steps) % n);
    match asks.as_slice() {
        [question, reply] if text::name_only(reply) => {
            let caps =
                re!("^who (?:sits|is seated|is sitting|is) (.+) @(\\d)$").captures(question)?;
            let steps = offset(group(&caps, 1), n)?;
            let from = text::digit(group(&caps, 2))?;
            let who = world::decide(n, 1, &clues, |w| seat(w, from, steps))?;
            name(who).map(str::to_string)
        }
        [question @ .., reply] if question.len() <= 1 => {
            let (stated, order) = text::array_reply(reply)?;
            // Where the list starts and whether it runs clockwise.
            let start = |caps: regex::Captures, from: usize, turn: usize| {
                Some((
                    text::digit(group(&caps, from))?,
                    group(&caps, turn) == "clockwise",
                ))
            };
            let (from, clockwise) = match question.first() {
                Some(q) => re!(
                    r"^starting (?:with|from|at) @(\d) and (?:going|moving|proceeding|reading|working) ",
                    turn!(),
                    "(?: (?:round|around) the table)?, who sits where$"
                )
                .captures(q)
                .filter(|_| order == " in that order")
                .and_then(|caps| start(caps, 1, 2))?,
                None => re!(
                    r"^,? starting (?:with|from|at) @(\d) and (?:going|moving|proceeding|reading) ",
                    turn!(),
                    "(?: (?:round|around) the table)?$"
                )
                .captures(order)
                .and_then(|caps| start(caps, 1, 2))
                .or_else(|| {
                    re!(
                        "^,? (?:in |going )",
                        turn!(),
                        r"(?: order| (?:round|around) the table)?,? starting (?:with|from|at) @(\d)$"
                    )
                    .captures(order)
                    .and_then(|caps| start(caps, 2, 1))
                })?,
            };
            let step = if clockwise { 1 } else { n - 1 };
            if stated.is_some_and(|s| s != n) {
                return None;
            }
            let order = world::decide(n, 1, &clues, |w| {
                (0..n)
                    .map(|at| seat(w, from, at * step))
                    .collect::<Option<Vec<_>>>()
            })?;
            text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
        }
        _ => None,
    }
}

// How many seats clockwise a described seat is from the person named after it.
fn offset(said: &str, n: usize) -> Option<usize> {
    if re!("^(?:directly |exactly |immediately |straight )?(?:opposite|across from|across the table from)$")
        .is_match(said)
    {
        return n.is_multiple_of(2).then_some(n / 2);
    }
    let caps = re!(
        "^(?:in the (?:seat|chair|place) )?(?:(immediately|directly|just|right)|([a-z0-9]+) (?:seats?|places?|chairs?)) ",
        turn!(),
        " (?:from|of)$"
    )
    .captures(said)?;
    let steps = match caps.get(2) {
        Some(word) => text::count(word.as_str()).filter(|k| (1..n).contains(k))?,
        None => 1,
    };
    Some(if group(&caps, 3) == "clockwise" {
        steps
    } else {
        n - steps
    })
}

fn clause_of(clause: &str, subject: Option<usize>, n: usize) -> Option<(Clue, Option<usize>)> {
    if let Some(caps) = re!(
        r"^@(\d) and @(\d) (?:(?:sit|are seated|are sitting|are|sat)( not)?|(do not|don't) sit) (.+) each other$"
    )
    .captures(clause)
    {
        let (a, b) = (text::digit(group(&caps, 1))?, group(&caps, 2));
        let negated = caps.get(3).is_some() || caps.get(4).is_some();
        let clue = tail(a, &format!("sits {} @{b}", group(&caps, 5)), n)?;
        return Some((clue.when(negated), None));
    }
    if let Some(caps) = re!(r"^neither @(\d) nor @(\d) (.+)$").captures(clause) {
        let rest = group(&caps, 3);
        let plain = !rest.contains("not ") && !rest.contains("n't ") && !rest.contains("neither ");
        let pair = [1, 2].map(|at| Some(tail(text::digit(group(&caps, at))?, rest, n)?.not()));
        let [Some(a), Some(b)] = pair else {
            return None;
        };
        return plain.then(|| (Clue::All(vec![a, b]), None));
    }
    let (who, rest) = match re!(r"^@(\d) (.+)$").captures(clause) {
        Some(caps) => (text::digit(group(&caps, 1))?, caps.get(2)?.as_str()),
        None => (subject?, clause),
    };
    Some((tail(who, rest, n)?, Some(who)))
}

fn tail(who: usize, rest: &str, n: usize) -> Option<Clue> {
    let me = Who::Person(who);
    let caps = re!(
        "^(?:(does not|doesn't) sit |(?:",
        sits!(),
        " )?(not )?)(.+)$"
    )
    .captures(rest)?;
    let negated = caps.get(1).is_some() || caps.get(2).is_some();
    let said = group(&caps, 3);
    let beside = |other: Who| Clue::Gap {
        a: me,
        b: other,
        lo: 1,
        hi: 1,
        span: Span::RoundApart,
    };
    let person = |caps: &regex::Captures, at: usize| text::digit(group(caps, at)).map(Who::Person);
    let clue = if let Some(caps) = re!(
        "^(?:directly |immediately |right )?(?:next to|beside|adjacent to) ",
        r"(neither |both )?@(\d)(?: (and|nor) @(\d))?$"
    )
    .captures(said)
    {
        let first = beside(person(&caps, 2)?);
        match (group(&caps, 1), group(&caps, 3)) {
            ("", "") => first,
            ("" | "both ", "and") => Clue::All(vec![first, beside(person(&caps, 4)?)]),
            ("neither ", "nor") => Clue::All(vec![first.not(), beside(person(&caps, 4)?).not()]),
            _ => return None,
        }
    } else if let Some(caps) =
        re!(r"^(?:immediately |directly )?between @(\d) and @(\d)$").captures(said)
    {
        Clue::All(vec![beside(person(&caps, 1)?), beside(person(&caps, 2)?)])
    } else {
        let caps = re!(r"^(.+) @(\d)$").captures(said)?;
        let steps = i32::try_from(offset(group(&caps, 1), n)?).ok()?;
        Clue::Gap {
            a: me,
            b: person(&caps, 2)?,
            lo: steps,
            hi: steps,
            span: Span::Round,
        }
    };
    Some(clue.when(negated))
}
