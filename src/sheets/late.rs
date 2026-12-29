//! Late fees from due and paid dates, with a stepped daily rate and a cap.

use super::exact::{count, date, dec, money, month, month_days, ordinal, whole, UNIT};
use super::text::{cell, context, group, intro, money_form, reply, set, table, taken, Doc};

enum Cap {
    /// Percent of a named column.
    Share(i128, String),
    Amount(i128),
}

#[derive(Default)]
struct Rules {
    on_time: bool,
    /// (later date column, earlier date column), when spelled out
    late: Option<Option<(String, String)>>,
    /// (rate, days at that rate, rate after)
    fee: Option<(i128, i128, i128)>,
    cap: Option<Cap>,
    /// (marker, date used in its place)
    unpaid: Option<(String, i128)>,
    ask: bool,
    form: bool,
}

fn cap(text: &str) -> Option<Cap> {
    if let Some(c) = re!(r"(?i-u)^(\d+(?:\.\d+)?)% of (?:the|its) (?:\w+ )?(\w+)$").captures(text) {
        return Some(Cap::Share(dec(group(&c, 1))?, group(&c, 2).into()));
    }
    let c = re!(r"(?-u)^\$(\d+(?:\.\d+)?)$").captures(text)?;
    Some(Cap::Amount(dec(group(&c, 1))?))
}

fn read(text: &str, ask: bool, context: &str, rules: &mut Rules) -> Option<()> {
    if ask {
        let asked = !rules.ask
            && (re!(r"(?i-u)^(?:what|how much) do (?:all )?the (?:late )?fees (?:add up to|come to|total|sum to)$").is_match(text)
                || re!(r"(?i-u)^what is the (?:total|sum) of (?:all )?(?:the )?(?:late )?fees$").is_match(text));
        rules.ask = asked;
        return asked.then_some(());
    }
    if let Some(rest) = reply(text) {
        rules.form = !rules.form && money_form(rest, context);
        return rules.form.then_some(());
    }
    if re!(r"(?i-u)^an? \w+ paid on or before (?:its|the) due date (?:has|incurs|attracts|pays|carries|gets) no (?:late )?fee$")
        .is_match(text)
    {
        rules.on_time = true;
        return Some(());
    }
    if let Some(c) = re!(r"(?i-u)^otherwise,? count the days late(?: \((?:the )?(\w+) date minus (?:the )?(\w+) date\))?$")
        .captures(text)
        .or_else(|| re!(r"(?i-u)^(?:the )?days late (?:is|are|equals?) (?:the )?(\w+) date minus (?:the )?(\w+) date$").captures(text))
    {
        let columns = c.get(1).map(|_| (group(&c, 1).into(), group(&c, 2).into()));
        return set(&mut rules.late, columns);
    }
    if let Some(c) = re!(
        r"(?i-u)^the (?:late )?fee is \$(\d+(?:\.\d+)?) for each of the first (\w+) days(?: late)?,? (?:plus|and|then) \$(\d+(?:\.\d+)?) for (?:each|every) (?:further |additional |extra )?day (?:after|beyond|past) (?:the (\w+)|that|those)(?:(?:,| but|, but) (?:is )?(?:never|not|capped at|limited to)(?: more than)? ([ -~]+))?$"
    )
    .captures(text)
    {
        let days = count(group(&c, 2)).filter(|d| *d >= 1)?;
        if c.get(4).is_some() && ordinal(group(&c, 4)) != Some(days) {
            return None;
        }
        if c.get(5).is_some() {
            set(&mut rules.cap, cap(group(&c, 5))?)?;
        }
        return set(&mut rules.fee, (dec(group(&c, 1))?, days, dec(group(&c, 3))?));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:the|a) (?:late )?fee (?:is|can be|may be) (?:never|not|capped at|limited to)(?: more than)? ([ -~]+)$"
    )
    .captures(text)
    {
        return set(&mut rules.cap, cap(group(&c, 1))?);
    }
    if let Some(c) = re!(
        r"(?i-u)^\w+ marked (\w+) are treated as if (?:they were |they had been )?paid on (\d{4}-\d{2}-\d{2})$"
    )
    .captures(text)
    {
        return set(&mut rules.unpaid, (group(&c, 1).to_ascii_lowercase(), date(group(&c, 2))?));
    }
    // A calendar reminder is accepted only when it is true.
    let c = re!(r"(?i-u)^(\w+) (\d{4}) has (\d+) days$").captures(text)?;
    (month_days(whole(group(&c, 2))?, month(group(&c, 1))?) == whole(group(&c, 3))).then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("ays late") || !task.contains('$') {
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
    let (rate, days, after) = rules.fee?;
    if !rules.on_time || !rules.ask || !rules.form {
        return None;
    }
    let (paid, due) = match rules.late? {
        Some((later, earlier)) => (table.col(&later)?, table.col(&earlier)?),
        None => (table.col("paid")?, table.col("due")?),
    };
    // The on-time rule speaks of the due date, so that must be the date subtracted.
    if paid == due || table.col("due") != Some(due) {
        return None;
    }
    let share = match &rules.cap {
        Some(Cap::Share(percent, word)) => Some((*percent, table.col(word)?)),
        _ => None,
    };
    // Fees are compared with the cap in hundredths of a percent of a ten-thousandth.
    let full = 100 * UNIT;
    let mut total = 0i128;
    for row in &table.rows {
        let settled = cell(row, paid);
        let when = match &rules.unpaid {
            Some((marker, stand_in)) if settled.eq_ignore_ascii_case(marker) => *stand_in,
            _ => date(settled)?,
        };
        let late = when - date(cell(row, due))?;
        if late <= 0 {
            continue;
        }
        let fee = rate
            .checked_mul(late.min(days))?
            .checked_add(after.checked_mul((late - days).max(0))?)?;
        let mut fee = fee.checked_mul(full)?;
        match &rules.cap {
            Some(Cap::Share(..)) => {
                let (percent, col) = share?;
                fee = fee.min(percent.checked_mul(dec(cell(row, col))?)?);
            }
            Some(Cap::Amount(most)) => fee = fee.min(most.checked_mul(full)?),
            None => {}
        }
        if fee % (UNIT * UNIT) != 0 {
            return None;
        }
        total = total.checked_add(fee)?;
    }
    money(total, UNIT * UNIT)
}
