//! Weighted means per group, with a row filter, rounding and a best group.

use super::exact::{count, dec, fixed, round, UNIT};
use super::filter::{clauses, condition, Test};
use super::text::{cell, group, intro, reply, same_word, set, table, taken, Doc, Table};

#[derive(Default)]
struct Rules {
    /// (group word, weight word, value word)
    mean: Option<(String, String, String)>,
    /// (weight, value, group, weight) as the spelled-out sum repeats them
    spelled: Option<(String, String, String, String)>,
    keep: Option<Vec<Test>>,
    drop: Option<Test>,
    places: Option<u32>,
    /// (group word, highest wanted)
    ask: Option<(String, bool)>,
    /// (group word, decimals in the sample)
    form: Option<(String, u32)>,
}

fn spelled(text: &str, rules: &mut Rules) -> Option<()> {
    let c = re!(
        r"(?i-u)^(?:that is,? |in other words,? )?(?:add up|sum|total) (?:the )?(\w+) (?:times|multiplied by) (?:the )?(\w+) (?:over|across|for) (?:the|that|each) (\w+)'s \w+,? (?:and )?then divide by (?:the|that|its) (?:\w+'s )?total (\w+)$"
    )
    .captures(text)?;
    set(
        &mut rules.spelled,
        (
            group(&c, 1).into(),
            group(&c, 2).into(),
            group(&c, 3).into(),
            group(&c, 4).into(),
        ),
    )
}

fn read(text: &str, ask: bool, table: &Table, rules: &mut Rules) -> Option<()> {
    if ask {
        let c = re!(r"(?i-u)^which (\w+) (?:scores|ranks|comes out|rates|is|comes) (highest|lowest|best|worst|top|bottom)$")
            .captures(text)
            .or_else(|| {
                re!(r"(?i-u)^which (\w+) has the (highest|lowest|best|worst) (?:weighted )?(?:mean|average|score)(?: score)?$")
                    .captures(text)
            })?;
        let high = matches!(
            group(&c, 2).to_ascii_lowercase().as_str(),
            "highest" | "best" | "top"
        );
        return set(&mut rules.ask, (group(&c, 1).into(), high));
    }
    if let Some(rest) = reply(text) {
        let c = re!(
            r#"(?i-u)^(?:one|a single) line(?: only)?,? (?:(?:in|of|with) the (?:form|format|shape)|like|such as|formatted as) ["'`]?(\w+) \d+\.(\d+)["'`]?$"#
        )
        .captures(rest)?;
        return set(
            &mut rules.form,
            (group(&c, 1).into(), group(&c, 2).len() as u32),
        );
    }
    if let Some(c) = re!(
        r"(?i-u)^for each (\w+),? (?:work out|compute|calculate|find|take) the (\w+)-weighted (?:mean|average) (?:of (?:the )?)?(\w+)(?:(?::|,| -) ([ -~]+))?$"
    )
    .captures(text)
    .or_else(|| {
        re!(
            r"(?i-u)^(?:work out|compute|calculate|find|take) (?:each|every) (\w+)'s (\w+)-weighted (?:mean|average) (?:of (?:the )?)?(\w+)(?:(?::|,| -) ([ -~]+))?$"
        )
        .captures(text)
    }) {
        if c.get(4).is_some() {
            spelled(group(&c, 4), rules)?;
        }
        return set(&mut rules.mean, (group(&c, 1).into(), group(&c, 2).into(), group(&c, 3).into()));
    }
    if let Some(c) = re!(
        r"(?i-u)^for each (\w+),? (?:work out|compute|calculate|find|take) the (?:mean|average) (\w+),? weighted by (?:the number of |its |their )?(\w+)$"
    )
    .captures(text)
    {
        return set(&mut rules.mean, (group(&c, 1).into(), group(&c, 3).into(), group(&c, 2).into()));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:use|count|include|consider|keep) only (?:the |those )?\w+ (?:with|that have|which have|having|that got|that received) ([ -~]+)$"
    )
    .captures(text)
    .or_else(|| {
        re!(r"(?i-u)^only (?:the |those )?\w+ (?:with|that have|which have|having) ([ -~]+?) (?:count|are used|are included|qualify)$")
            .captures(text)
    }) {
        let tests: Option<Vec<Test>> = clauses(group(&c, 1)).into_iter().map(|p| condition(p, table)).collect();
        return set(&mut rules.keep, tests?);
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:ignore|skip|exclude|leave out|drop|disregard) (?:any |all |every )?\w+ (?:with|that have|that has|which have|having) ([ -~]+)$"
    )
    .captures(text)
    {
        return set(&mut rules.drop, condition(group(&c, 1), table)?);
    }
    if let Some(c) = re!(
        r"(?i-u)^round (?:(?:each|every|the) (?:\w+'s |\w+ )?(?:mean|average|result|score)s?(?: score)? )?to (\w+) (?:decimal places?|decimals)$"
    )
    .captures(text)
    {
        let places = count(group(&c, 1)).filter(|p| (1..=4).contains(p))?;
        return set(&mut rules.places, places as u32);
    }
    spelled(text, rules)
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("weighted") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if read(&sentence.text, sentence.ask, &table, &mut rules).is_none()
            && !(i == 0 && intro(sentence, &taken(&[&table])))
        {
            return None;
        }
    }
    let (unit, weight, value) = rules.mean?;
    let (asked, high) = rules.ask?;
    let (shown, sample) = rules.form?;
    let places = rules.places?;
    if !same_word(&asked, &unit) || !same_word(&shown, &unit) || sample != places {
        return None;
    }
    if let Some((w, v, g, total)) = &rules.spelled {
        if ![(w, &weight), (v, &value), (g, &unit), (total, &weight)]
            .iter()
            .all(|(a, b)| same_word(a, b))
        {
            return None;
        }
    }
    let (by, w, v) = (table.col(&unit)?, table.col(&weight)?, table.col(&value)?);
    if by == w || by == v || w == v || table.is_number(by) {
        return None;
    }
    let mut names: Vec<&str> = Vec::new();
    let mut sums: Vec<(i128, i128)> = Vec::new();
    for row in &table.rows {
        let mut pass = true;
        for test in rules.keep.iter().flatten() {
            pass &= test.holds(row)?;
        }
        if let Some(test) = &rules.drop {
            pass &= !test.holds(row)?;
        }
        // Small bounds keep the cross products below well inside the integer range.
        let (amount, score) = (dec(cell(row, w))?, dec(cell(row, v))?);
        let name = cell(row, by);
        if name.is_empty() || amount > 100_000 * UNIT || score > 100_000 * UNIT {
            return None;
        }
        if !pass {
            continue;
        }
        let at = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            sums.push((0, 0));
            names.len() - 1
        });
        let slot = sums.get_mut(at)?;
        *slot = (slot.0 + amount * score, slot.1 + amount * UNIT);
    }
    // Means compare exactly, as fractions; the rounded figures must still tell them apart.
    let mut scored: Vec<(&str, i128, i128, i128)> = Vec::new();
    for (name, (top, bottom)) in names.iter().zip(sums) {
        if bottom == 0 {
            return None;
        }
        scored.push((name, top, bottom, round(top, bottom, places)?));
    }
    scored.sort_by(|a, b| {
        let way = (a.1 * b.2).cmp(&(b.1 * a.2));
        if high {
            way.reverse()
        } else {
            way
        }
    });
    let (best, next) = (scored.first()?, scored.get(1));
    if next.is_some_and(|n| n.3 == best.3) {
        return None;
    }
    Some(format!("{} {}", best.0, fixed(best.3, places)?))
}
