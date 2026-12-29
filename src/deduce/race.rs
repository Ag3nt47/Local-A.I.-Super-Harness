//! Finishing orders: who came where in a race with no ties, from clues
//! that place the runners relative to each other.

use super::text::{self, group, Sentence};
use super::world::{self, Clue, Span, Who};

macro_rules! ran {
    () => {
        "(?:finished|came in|came|was|is|placed|ended up|ended|crossed the line|crossed the finish line)"
    };
}

pub(super) fn solve(sentences: &[Sentence]) -> Option<String> {
    let (first, rest) = sentences.split_first()?;
    let caps = re!(
        r"^(\w+) ([a-z]+)(?:",
        aside!(),
        ")? (?:finished|completed|ran|swam|rowed|crossed)",
        "(?: (?:a|the|their) (?:[a-z]+ )?(?:race|sprint|marathon|run|swim|heat|final|course|line))?",
        ",? (?:with no ties|without ties|without any ties)$"
    )
    .captures(first.text)?;
    let n = text::count(&group(&caps, 1).to_ascii_lowercase())?;
    let noun = group(&caps, 2);
    let people = match caps.get(3) {
        Some(list) => text::names(list.as_str())?,
        None => text::gather_names(rest),
    };
    if people.len() != n || !(2..=8).contains(&n) {
        return None;
    }
    let read = |clause: &str, subject: Option<usize>| clause_of(clause, subject, n, noun);
    let mut clues = Vec::new();
    for sentence in rest.iter().take_while(|s| !s.ask) {
        let line = text::canon(sentence.text, &people, &[]);
        match text::compound(&line, None, 4, &read) {
            Some(clue) => clues.push(clue),
            None => break,
        }
    }
    let ask: Vec<String> = rest
        .get(clues.len()..)?
        .iter()
        .map(|s| text::canon(s.text, &people, &[]))
        .collect();
    let asks: Vec<&str> = ask.iter().map(String::as_str).collect();
    if clues.is_empty() {
        return None;
    }
    let name = |at: usize| people.get(at).map(String::as_str);
    match asks.as_slice() {
        [question, reply] if text::name_only(reply) => {
            let place = asked_place(question, n)?;
            let who = world::decide(n, 1, &clues, |w| w.holder(0, place))?;
            name(who).map(str::to_string)
        }
        [question @ .., reply] if question.len() <= 1 => {
            let fine = question.first().is_none_or(|q| {
                re!("^(?:in )?(?:what|which) order did (?:they|the [a-z]+) finish$").is_match(q)
            });
            let (stated, order) = text::array_reply(reply)?;
            let sorted = re!(
                "^ in (?:finishing order|the order (?:in which )?they finished|order of finish(?:ing)?)",
                "(?:,? (?:from )?(?:first|1st)(?: place)? to last(?: place)?|,? winner first)?$"
            )
            .is_match(order);
            if !fine || !sorted || stated.is_some_and(|s| s != n) {
                return None;
            }
            let order = world::decide(n, 1, &clues, |w| {
                (0..n).map(|at| w.holder(0, at)).collect::<Option<Vec<_>>>()
            })?;
            text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
        }
        _ => None,
    }
}

// "Who finished third?" names a place, counted from zero.
fn asked_place(question: &str, n: usize) -> Option<usize> {
    if re!("^who won(?: the race)?$").is_match(question) {
        return Some(0);
    }
    let caps = re!("^who (?:", ran!(), " )?(?:in )?([a-z0-9]+)(?: place)?$").captures(question)?;
    place(group(&caps, 1), n)
}

fn place(word: &str, n: usize) -> Option<usize> {
    match word {
        "last" => n.checked_sub(1),
        _ => text::ordinal(word).filter(|at| *at <= n).map(|at| at - 1),
    }
}

fn clause_of(
    clause: &str,
    subject: Option<usize>,
    n: usize,
    noun: &str,
) -> Option<(Clue, Option<usize>)> {
    let runner = |caps: &regex::Captures, at: usize| text::digit(group(caps, at));
    if let Some(caps) = re!(
        "^(?:there (?:was|were) )?(exactly|at least|at most) ([a-z0-9]+) (?:([a-z]+) )??(?:",
        ran!(),
        r" )?between @(\d) and @(\d)$"
    )
    .captures(clause)
    {
        let (a, b) = (
            Who::Person(runner(&caps, 4)?),
            Who::Person(runner(&caps, 5)?),
        );
        if caps.get(3).is_some_and(|m| !text::member(m.as_str(), noun)) {
            return None;
        }
        let k = i32::try_from(text::count(group(&caps, 2))?).ok()? + 1;
        let (lo, hi) = match group(&caps, 1) {
            "exactly" => (k, k),
            "at least" => (k, i32::MAX),
            _ => (1, k),
        };
        return Some((
            Clue::Gap {
                a,
                b,
                lo,
                hi,
                span: Span::Apart,
            },
            None,
        ));
    }
    if let Some(caps) = re!(r"^neither @(\d) nor @(\d) (.+)$").captures(clause) {
        let rest = group(&caps, 3);
        let plain = !rest.contains("not ") && !rest.contains("n't ");
        let both = [
            tail(runner(&caps, 1)?, rest, n)?.not(),
            tail(runner(&caps, 2)?, rest, n)?.not(),
        ];
        return plain.then(|| (Clue::All(both.into()), None));
    }
    let (who, rest) = match re!(r"^@(\d) (.+)$").captures(clause) {
        Some(caps) => (runner(&caps, 1)?, caps.get(2)?.as_str()),
        None => (subject?, clause),
    };
    Some((tail(who, rest, n)?, Some(who)))
}

// What is said about one runner once the name is taken off.
fn tail(who: usize, rest: &str, n: usize) -> Option<Clue> {
    let me = Who::Person(who);
    let first = Clue::At(me, 1);
    match rest {
        "won" | "won the race" => return Some(first),
        "did not win" | "didn't win" | "did not win the race" => return Some(first.not()),
        _ => {}
    }
    if let Some(caps) =
        re!(r"^(did not |didn't )?(beat|defeated?|lost to|lose to) @(\d)$").captures(rest)
    {
        let other = Who::Person(text::digit(group(&caps, 3))?);
        let lost = group(&caps, 2).starts_with("lo");
        let clue = if lost {
            Clue::later(me, other)
        } else {
            Clue::later(other, me)
        };
        return Some(clue.when(caps.get(1).is_some()));
    }
    let caps = re!(
        "^(?:(did not|didn't) (?:finish|come in|come|place|end up|end) |",
        ran!(),
        " (not )?|(not ))?(.+)$"
    )
    .captures(rest)?;
    let negated = (1..=3).any(|at| caps.get(at).is_some());
    let said = group(&caps, 4);
    let ahead = |word: &str| matches!(word, "ahead of" | "in front of" | "before" | "earlier than");
    let clue = if let Some(caps) =
        re!("^(?:in )?(?:the )?([a-z0-9]+)(?: place| position)?$").captures(said)
    {
        Clue::At(me, 1 << place(group(&caps, 1), n)?)
    } else if let Some(caps) = re!(
        "^(?:in the (?:place|position) )?(immediately |directly |right |just |somewhere )?",
        r"(ahead of|in front of|before|earlier than|behind|after|later than) @(\d)$"
    )
    .captures(said)
    {
        let other = Who::Person(text::digit(group(&caps, 3))?);
        let (front, back) = if ahead(group(&caps, 2)) {
            (me, other)
        } else {
            (other, me)
        };
        match group(&caps, 1) {
            "" | "somewhere " => Clue::later(back, front),
            _ => Clue::after(back, front, 1),
        }
    } else if let Some(caps) = re!(
        "^(exactly |at least |at most )?([a-z0-9]+) (?:places?|positions?|spots?) ",
        r"(ahead of|in front of|before|behind|after) @(\d)$"
    )
    .captures(said)
    {
        let other = Who::Person(text::digit(group(&caps, 4))?);
        let (front, back) = if ahead(group(&caps, 3)) {
            (me, other)
        } else {
            (other, me)
        };
        let k = i32::try_from(text::count(group(&caps, 2))?).ok()?;
        let (lo, hi) = match group(&caps, 1) {
            "at least " => (k, i32::MAX),
            "at most " => (1, k),
            _ => (k, k),
        };
        Clue::Gap {
            a: back,
            b: front,
            lo,
            hi,
            span: Span::Signed,
        }
    } else {
        let caps = re!(r"^(?:somewhere )?between @(\d) and @(\d)$").captures(said)?;
        let one = Who::Person(text::digit(group(&caps, 1))?);
        let two = Who::Person(text::digit(group(&caps, 2))?);
        Clue::Any(vec![
            Clue::All(vec![Clue::later(me, one), Clue::later(two, me)]),
            Clue::All(vec![Clue::later(me, two), Clue::later(one, me)]),
        ])
    };
    Some(clue.when(negated))
}
