//! A single culprit behind a set of statements of which a known number
//! are true: every suspect is tried against every way the statements
//! could be true or false.

use super::text::{self, group, Sentence};
use super::truth::{joined, spoken, Claim};

pub(super) fn solve(sentences: &[Sentence]) -> Option<String> {
    let (first, rest) = sentences.split_first()?;
    let caps = re!(
        r"^(?:Exactly one|Only one|One) of (?:(?:the )?(\w+) ([a-z]+)",
        aside!(),
        "|",
        names!(),
        ") ([a-z].+)$"
    )
    .captures(first.text)?;
    let people = text::names(caps.get(3).or(caps.get(4))?.as_str())?;
    let noun = group(&caps, 2);
    let n = people.len();
    if caps
        .get(1)
        .is_some_and(|m| text::count(m.as_str()) != Some(n))
    {
        return None;
    }
    let deed = group(&caps, 5);

    // Statements and the sentence saying how many of them are true.
    let mut talk: Vec<(usize, String)> = Vec::new();
    let mut tally: Option<String> = None;
    let mut used = 0;
    for sentence in rest.iter().take_while(|s| !s.ask) {
        if let Some((speaker, said)) = spoken(sentence) {
            let me = people.iter().position(|p| p == speaker)?;
            talk.push((me, text::canon(said, &people, &[])));
        } else if tally.is_none() {
            tally = Some(sentence.text.to_ascii_lowercase());
        } else {
            break;
        }
        used += 1;
    }
    let total = talk.len();
    if !(2..=8).contains(&total) {
        return None;
    }
    let caps = re!(
        r"^(exactly|only) (\w+) (?:of (?:these |the |those )?(?:(\w+) )?)?([a-z]+) (?:is|are) ",
        "(true|telling the truth|false|lying)",
        r"(?:[,;]? (?:and )?the (?:other|rest)(?: (\w+))? (?:is|are) (true|telling the truth|false|lying))?$"
    )
    .captures(tally.as_deref()?)?;
    let truth = |word: &str| matches!(word, "true" | "telling the truth");
    let k = text::count(group(&caps, 2))?;
    let stated = caps.get(3).map(|m| text::count(m.as_str()));
    let others = caps.get(6).map(|m| text::count(m.as_str()));
    // Counting speakers instead of statements needs one statement each.
    let per_person = !matches!(
        group(&caps, 4),
        "statements" | "statement" | "claims" | "claim"
    );
    if per_person && !text::member(group(&caps, 4), noun) {
        return None;
    }
    let once = (0..n).all(|p| talk.iter().filter(|(me, _)| *me == p).count() == 1);
    let rest_fits = caps
        .get(7)
        .is_none_or(|m| truth(m.as_str()) != truth(group(&caps, 5)));
    if k > total
        || stated.is_some_and(|s| s != Some(total))
        || others.is_some_and(|o| o != Some(total - k))
        || (per_person && !once)
        || !rest_fits
    {
        return None;
    }
    let wanted = if truth(group(&caps, 5)) { k } else { total - k };

    let index = |who: usize| {
        let mut own = talk.iter().enumerate().filter(|(_, (me, _))| *me == who);
        own.next()
            .filter(|_| own.next().is_none())
            .map(|(at, _)| at)
    };
    let mut claims = Vec::new();
    for (me, said) in &talk {
        claims.push(joined(said, &|said| deed_claim(said, *me, n, &index))?);
    }
    // One person must be the only fit, under either reading of "or".
    let guilty = |strict: bool| {
        let fits = |who: &usize| {
            (0..1u32 << total).any(|bits| {
                bits.count_ones() as usize == wanted
                    && claims
                        .iter()
                        .enumerate()
                        .all(|(at, c)| c.holds(bits, *who, strict) == (bits >> at & 1 == 1))
            })
        };
        let mut all = (0..n).filter(fits);
        all.next().filter(|_| all.next().is_none())
    };
    let who = guilty(false).filter(|who| guilty(true) == Some(*who))?;

    let [question, reply] = rest.get(used..)? else {
        return None;
    };
    let asked = question.text.strip_prefix("Who ")?;
    let stock = [
        "did it",
        "was it",
        "is the culprit",
        "is responsible",
        "is guilty",
    ]
    .contains(&asked);
    let whole = |tail: &str| tail.is_empty() || tail.starts_with(' ');
    let same_deed = asked.contains(' ') && deed.strip_prefix(asked).is_some_and(whole);
    if !(stock || same_deed) || !question.ask || !text::name_only(&reply.text.to_ascii_lowercase())
    {
        return None;
    }
    people.get(who).cloned()
}

// One statement about who did it, said by `me`.
fn deed_claim(
    said: &str,
    me: usize,
    n: usize,
    index: &dyn Fn(usize) -> Option<usize>,
) -> Option<Claim> {
    let person = |token: &str| match token {
        "i" | "me" => Some(me),
        _ => token
            .strip_prefix('@')
            .and_then(text::digit)
            .filter(|p| *p < n),
    };
    let any = |list: &str, join: &str| -> Option<Claim> {
        let parts = text::split_list(list);
        let joins = list.matches(" and ").count()
            + list.matches(" or ").count()
            + list.matches(" nor ").count();
        if parts.len() > 1 && (joins != 1 || !list.contains(join)) {
            return None;
        }
        let did: Option<Vec<Claim>> = parts
            .into_iter()
            .map(|p| person(p).map(Claim::Did))
            .collect();
        Some(Claim::Any(did?))
    };
    if let Some(caps) = re!(r"^it (?:was|is)(n't| not)? (?:one of |either )?((?:@\d|me)(?:, (?:@\d|me))*(?:,? or (?:@\d|me))?)$").captures(said) {
        return Some(any(group(&caps, 2), " or ")?.when(caps.get(1).is_some()));
    }
    if let Some(caps) = re!(r"^it (?:was|is) neither (@\d|me) nor (@\d|me)$").captures(said) {
        let pair = [1, 2].map(|at| person(group(&caps, at)).map(Claim::Did));
        let [Some(a), Some(b)] = pair else {
            return None;
        };
        return Some(Claim::Any(vec![a, b]).when(true));
    }
    if let Some(caps) = re!(
        r"^((?:@\d|i)(?:, (?:@\d|i))*(?:,? or (?:@\d|i))?) (?:did it|(did not do it|didn't do it))$"
    )
    .captures(said)
    {
        let single = !group(&caps, 1).contains(' ');
        if caps.get(2).is_some() && !single {
            return None;
        }
        return Some(any(group(&caps, 1), " or ")?.when(caps.get(2).is_some()));
    }
    if let Some(caps) =
        re!(r"^(@\d|i) (?:is|am|was) (not )?(?:(the one|the culprit|guilty|responsible)|innocent)$")
            .captures(said)
    {
        let innocent = caps.get(3).is_none();
        return Some(Claim::Did(person(group(&caps, 1))?).when(caps.get(2).is_some() != innocent));
    }
    let caps = re!(
        r"^(@\d)(?: (?:(is lying|lied|is not telling the truth)|is telling the truth|told the truth)",
        r"|'s statement is (?:(false|not true)|true))$"
    )
    .captures(said)?;
    let lying = caps.get(2).is_some() || caps.get(3).is_some();
    Some(Claim::True(index(person(group(&caps, 1))?)?).when(lying))
}
