//! Metered usage billed in price bands, with a discount flag and a flat charge.

use super::exact::{count, dec, money, ordinal, whole, UNIT};
use super::filter::clauses;
use super::text::{
    cell, context, flag, group, intro, money_form, reply, same_word, set, table, taken, Doc,
};

/// (size, stated range, rate)
type Band = (i128, Option<(i128, i128)>, i128);

#[derive(Default)]
struct Rules {
    /// (later reading, earlier reading)
    usage: Option<(String, String)>,
    first: Option<(i128, i128)>,
    next: Vec<Band>,
    beyond: Option<(i128, i128)>,
    units: Vec<String>,
    /// (flag column, percent off)
    discount: Option<(String, i128)>,
    fixed: Option<i128>,
    /// stated number of rows, when given
    ask: Option<Option<i128>>,
    form: bool,
}

fn band(clause: &str, rules: &mut Rules) -> Option<()> {
    if let Some(c) = re!(
        r"(?i-u)^the first (\d+) ([a-z ]+?) (?:cost|costs|are charged at|are billed at|are) \$(\d+(?:\.\d+)?)(?: each| apiece| per [a-z ]+)?$"
    )
    .captures(clause)
    {
        rules.units.push(group(&c, 2).to_ascii_lowercase());
        return set(&mut rules.first, (whole(group(&c, 1))?, dec(group(&c, 3))?));
    }
    if let Some(c) = re!(
        r"(?i-u)^the next (\d+)(?: [a-z ]+?)?(?: \(the (\w+) to (?:the )?(\w+)\))? (?:cost|costs|are charged at|are billed at|are) \$(\d+(?:\.\d+)?)(?: each| apiece| per [a-z ]+)?$"
    )
    .captures(clause)
    {
        let range = match c.get(2) {
            Some(_) => Some((ordinal(group(&c, 2))?, ordinal(group(&c, 3))?)),
            None => None,
        };
        rules.next.push((whole(group(&c, 1))?, range, dec(group(&c, 4))?));
        return Some(());
    }
    let c = re!(
        r"(?i-u)^(?:every|each|any) ([a-z ]+?) (?:beyond|above|over|after|past) (?:the first )?(\d+) (?:costs?|is charged at|is billed at|is) \$(\d+(?:\.\d+)?)(?: each| apiece)?$"
    )
    .captures(clause)?;
    rules.units.push(group(&c, 1).to_ascii_lowercase());
    set(
        &mut rules.beyond,
        (whole(group(&c, 2))?, dec(group(&c, 3))?),
    )
}

fn read(text: &str, ask: bool, context: &str, rules: &mut Rules) -> Option<()> {
    if ask {
        let c = re!(
            r"(?i-u)^(?:what is the total (?:billed|charged|bill|charge|amount billed|amount charged)|how much is (?:billed|charged) in total) (?:across|for|over) (?:all )?(?:the )?(?:(\w+) )?\w+$"
        )
        .captures(text)?;
        let stated = match c.get(1) {
            Some(m) => Some(count(m.as_str())?),
            None => None,
        };
        return set(&mut rules.ask, stated);
    }
    if let Some(rest) = reply(text) {
        rules.form = !rules.form && money_form(rest, context);
        return rules.form.then_some(());
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:usage|consumption)(?: in [a-z ]+?)? is (?:the )?(\w+)(?: meter)?(?: reading)? minus (?:the )?(\w+)(?: one| reading| meter reading)?$"
    )
    .captures(text)
    .or_else(|| {
        re!(
            r"(?i-u)^(?:usage|consumption)(?: in [a-z ]+?)? is the difference between the (\w+) and (?:the )?(\w+)(?: meter)? readings$"
        )
        .captures(text)
    }) {
        return set(&mut rules.usage, (group(&c, 1).into(), group(&c, 2).into()));
    }
    if let Some(c) = re!(
        r"(?i-u)^\w+ marked (\w+) (?:get|receive|are given|have) (?:a )?(\d+(?:\.\d+)?)% (?:off|discount on|reduction on|reduction in) (?:the|their) usage (?:cost|charge)s?$"
    )
    .captures(text)
    .or_else(|| {
        re!(
            r"(?i-u)^(\w+) \w+ (?:get|receive|are given|have) (?:a )?(\d+(?:\.\d+)?)% (?:off|discount on|reduction on|reduction in) (?:the|their) usage (?:cost|charge)s?$"
        )
        .captures(text)
    }) {
        return set(&mut rules.discount, (group(&c, 1).into(), dec(group(&c, 2))?));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:every|each) \w+ (?:then |also )?pays a (?:fixed|flat|standing) \$(\d+(?:\.\d+)?) (?:[a-z]+ )?(?:charge|fee)(?: on top)?(?:, which is (?:never|not) discounted)?$"
    )
    .captures(text)
    {
        return set(&mut rules.fixed, dec(group(&c, 1))?);
    }
    // Bands may share a sentence or have one each; all of a sentence must be bands.
    let mut trial = Rules {
        first: rules.first,
        beyond: rules.beyond,
        ..Rules::default()
    };
    for clause in clauses(text) {
        band(clause, &mut trial)?;
    }
    rules.first = trial.first;
    rules.beyond = trial.beyond;
    rules.next.extend(trial.next);
    rules.units.extend(trial.units);
    Some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("he first ") || !task.contains("eading") || !task.contains('$') {
        return None;
    }
    let table = table(block)?;
    let context = context(doc);
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if read(&sentence.text, sentence.ask, &context, &mut rules).is_none()
            && !(i == 0 && intro(sentence, &taken(&[&table])))
        {
            return None;
        }
    }
    let (later, earlier) = rules.usage?;
    let (first_size, first_rate) = rules.first?;
    let stated = rules.ask?;
    if !rules.form || stated.is_some_and(|n| n != table.rows.len() as i128) {
        return None;
    }
    let unit = rules.units.first()?;
    if !rules.units.iter().all(|u| same_word(u, unit)) {
        return None;
    }
    // Bands as (upper edge, rate); the stated ranges and the final edge must line up.
    let mut bands = vec![(first_size, first_rate)];
    let mut edge = first_size;
    for (size, range, rate) in &rules.next {
        if range.is_some_and(|(from, to)| from != edge + 1 || to != edge + size) || *size == 0 {
            return None;
        }
        edge += size;
        bands.push((edge, *rate));
    }
    let last_rate = match rules.beyond {
        Some((from, rate)) if from == edge => Some(rate),
        Some(_) => return None,
        None => None,
    };
    let (now, before) = (table.col(&later)?, table.col(&earlier)?);
    let marked = match &rules.discount {
        Some((word, percent)) => {
            let col = table.col(word)?;
            if !table.is_flag(col) || *percent > 100 * UNIT {
                return None;
            }
            Some((col, *percent))
        }
        None => None,
    };
    // Amounts are held in units of a ten-thousandth cubed over a hundred, so the
    // percentage and both decimal scales divide out exactly at the end.
    let full = 100 * UNIT;
    let mut total = 0i128;
    for row in &table.rows {
        let used = dec(cell(row, now))? - dec(cell(row, before))?;
        if used < 0 {
            return None;
        }
        let (mut cost, mut floor) = (0i128, 0i128);
        for (edge, rate) in &bands {
            let top = used.min(edge * UNIT);
            if top > floor {
                cost = cost.checked_add((top - floor).checked_mul(*rate)?)?;
            }
            floor = edge * UNIT;
        }
        if used > floor {
            cost = cost.checked_add((used - floor).checked_mul(last_rate?)?)?;
        }
        let share = match marked {
            Some((col, percent)) if flag(cell(row, col))? => full - percent,
            _ => full,
        };
        let fixed = rules
            .fixed
            .unwrap_or(0)
            .checked_mul(UNIT)?
            .checked_mul(full)?;
        let bill = cost.checked_mul(share)?.checked_add(fixed)?;
        // No rounding rule is given, so a bill must already be whole cents.
        if bill % (UNIT * UNIT * UNIT) != 0 {
            return None;
        }
        total = total.checked_add(bill)?;
    }
    money(total, UNIT * UNIT * UNIT)
}
