//! Reading a roll of dice: how many dice with how many sides, what is
//! known about the numbers and what is asked.
use super::dice::{event, Event, OUTCOMES};
use super::plain::aside;
use super::text::{cap, cut, fraction, idle, named, number, small, Reply};
use super::Question;

/// The dice as (how many, how many sides), taken out of the text. The dice
/// have to be called fair in some way.
fn rolled(text: &mut String) -> Option<(usize, u64)> {
    let pattern = re!(
        r"(?:\b(?:you|we|i|she|he|they|someone) )?",
        r"(?:\b(?P<act>rolls?|throws?|tosses?|casts?|rolling|throwing|tossing) )?",
        r"(?:\b(?P<n>",
        num!(),
        r")|\b(?:a|one|a single)) (?P<adj>(?:(?:fair|standard|ordinary|unbiased|regular",
        r"|normal|cubical|identical|[a-z0-9]+-sided),? )*)(?:dice|die)\b",
        r"(?P<done> (?:are|is|get|gets|being|has been|have been) (?:all )?",
        r"(?:rolled|thrown|tossed|cast))?(?: (?P<times>once|twice|thrice|",
        num!(),
        r" times))?(?: together| at once| simultaneously| at the same time)?"
    );
    cut(text, pattern, |found| {
        let mut sides = 6;
        let mut fair = false;
        for word in named(found, "adj").split([' ', ',']) {
            match word.strip_suffix("-sided") {
                Some(count) => sides = number(count)?,
                None => fair |= !matches!(word, "" | "cubical" | "identical"),
            }
        }
        let times = match named(found, "times") {
            "" | "once" => 1,
            "twice" => 2,
            "thrice" => 3,
            times => small(times.strip_suffix(" times")?)?,
        };
        let dice = match found.name("n") {
            Some(count) => small(count.as_str())?,
            None => 1,
        };
        // "Two dice are rolled twice" does not say what is added up.
        if dice > 1 && times > 1 {
            return None;
        }
        // Called fair, the dice need no verb: "three fair dice sum to 14".
        fair.then_some((dice.checked_mul(times)?, sides))
    })
}

pub(super) fn solve(question: &Question) -> Option<String> {
    let (ask, setup) = question.low.split_last()?;
    if question.reply != Some(Reply::Fraction) || setup.len() > 3 {
        return None;
    }
    if !question
        .low
        .iter()
        .any(|s| s.contains("dice") || s.contains(" die"))
    {
        return None;
    }
    let found = re!(
        r"^(?:(?P<pre>.+?),? )?(?:then )?(?:what is|what's|find|calculate|determine|compute",
        r"|work out|give|state) the (?:conditional )?(?:probability|chance|likelihood) that ",
        r"(?P<e>.+?)(?:,? (?:given that|if|given|assuming that|knowing that) (?P<g>.+))?$"
    )
    .captures(ask)?;
    // What is known: stated before the question, after it, or as plain
    // fact in the sentences that describe the roll.
    let mut known: Vec<String> = Vec::new();
    known.extend(found.name("g").map(|m| m.as_str().to_string()));
    let mut parts: Vec<String> = setup.to_vec();
    let mut points_back = false;
    if let Some(pre) = found.name("pre").map(|m| m.as_str()) {
        let back = re!(
            r"^(?:given|knowing|assuming|in|under|on|with|conditional on) ",
            r"(?:that|this|these|those)(?: (?:case|condition|information|fact|in mind))?$"
        );
        if back.is_match(pre) {
            points_back = true;
        } else {
            // A fact about the numbers, or the roll itself ("if three fair
            // dice are rolled, ...").
            let fact = [
                "given that ",
                "if ",
                "knowing that ",
                "assuming that ",
                "when ",
            ]
            .iter()
            .find_map(|lead| pre.strip_prefix(lead))?;
            parts.push(fact.to_string());
        }
    }
    let mut roll = None;
    let mut stated = Vec::new();
    for (at, part) in parts.iter_mut().enumerate() {
        // An opening "suppose" only introduces the roll.
        let lead = re!(r"^(?:suppose|assume|imagine|say)(?: that)? ").find(part);
        if let Some(lead) = lead.filter(|_| at == 0) {
            part.replace_range(lead.range(), "");
        }
        let Some(found) = rolled(part) else {
            // Before the roll, a sentence may just set the scene.
            if roll.is_some() || !aside(part) {
                stated.push(part.clone());
            }
            continue;
        };
        if roll.replace(found).is_some() {
            return None;
        }
        let (before, after) = part.split_once('~')?;
        if !idle(before, &["when", "if"]) {
            return None;
        }
        let after =
            re!(r"^[,; ]*(?:(?:and|where|so that|such that) )?(?:that )?").replace(after, "");
        if !after.trim().is_empty() {
            stated.push(after.trim().to_string());
        }
    }
    // "... that at least one of three fair dice shows a 4": the dice are
    // introduced inside the question itself.
    let mut asked = named(&found, "e").to_string();
    if roll.is_none() {
        roll = cut(
            &mut asked,
            re!(
                r"\b(?P<n>",
                num!(),
                r") (?P<adj>(?:(?:fair|standard|ordinary|unbiased|regular|normal),? ",
                r"|[a-z0-9]+-sided,? )+)dice\b"
            ),
            |found| {
                let adjectives = named(found, "adj");
                let sides = match re!(r"([a-z0-9]+)-sided").captures(adjectives) {
                    Some(sided) => number(cap(&sided, 1))?,
                    None => 6,
                };
                let fair = adjectives
                    .split([' ', ','])
                    .any(|word| !word.is_empty() && !word.ends_with("-sided"));
                fair.then_some((small(named(found, "n"))?, sides))
            },
        );
        asked = asked.replace(" ~ ", "the dice");
    }
    let (dice, sides) = roll?;
    if points_back && stated.is_empty() {
        return None;
    }
    known.extend(stated);
    let outcomes = sides.checked_pow(u32::try_from(dice).ok()?)?;
    if !(1..=8).contains(&dice) || !(2..=20).contains(&sides) || outcomes > OUTCOMES {
        return None;
    }
    let wanted = event(&asked, dice, sides)?;
    // A fact that follows the dice directly has them as its subject.
    let given: Vec<Event> = known
        .iter()
        .map(|text| {
            event(text, dice, sides).or_else(|| event(&format!("the dice {text}"), dice, sides))
        })
        .collect::<Option<_>>()?;
    let given = Event::All(given);
    let (mut hits, mut base) = (0u128, 0u128);
    let mut roll = vec![1u64; dice];
    for _ in 0..outcomes {
        if given.holds(&roll)? {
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
