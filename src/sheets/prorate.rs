//! Monthly plans charged by days held, summed per member with a minimum bill.

use super::exact::{dec, month, show, whole, UNIT};
use super::text::{cell, group, intro, list, reply, same_word, set, table, taken, Doc};

#[derive(Default)]
struct Rules {
    /// (month, days)
    month: Option<(String, i128)>,
    /// (plan column word, divisor)
    charge: Option<(String, i128)>,
    /// (first-day column, last-day column); stating it says both ends count
    both: Option<(String, String)>,
    summed: Option<String>,
    /// (member word, month named, floor)
    least: Option<(String, String, i128)>,
    rates: Option<Vec<(String, i128)>>,
    /// (member word, month named)
    form: Option<(String, String)>,
}

fn read(text: &str, rules: &mut Rules) -> Option<()> {
    if let Some(rest) = reply(text) {
        let c = re!(
            r"(?i-u)^a json object (?:mapping|that maps|which maps) each (\w+) to (?:their|its|the|his or her) (?:(\w+) )?(?:bill|total|charge)(?: in dollars)?(?:,? as (?:a )?(?:plain )?numbers?)?$"
        )
        .captures(rest)?;
        return set(&mut rules.form, (group(&c, 1).into(), group(&c, 2).into()));
    }
    if let Some(c) = re!(r"(?i-u)^(\w+) has (\d+) days$").captures(text) {
        return set(
            &mut rules.month,
            (group(&c, 1).into(), whole(group(&c, 2))?),
        );
    }
    if let Some(c) = re!(
        r"(?i-u)^for each row(?: below)?,? the charge is the (\w+)'s monthly rate times the days held,? divided by (\d+)(?:,? where days held counts both the ([\w ]+?) and the ([\w ]+))?$"
    )
    .captures(text)
    {
        if c.get(3).is_some() {
            set(&mut rules.both, (group(&c, 3).into(), group(&c, 4).into()))?;
        }
        return set(&mut rules.charge, (group(&c, 1).into(), whole(group(&c, 2))?));
    }
    if let Some(c) =
        re!(r"(?i-u)^days held counts? both the ([\w ]+?) and the ([\w ]+)$").captures(text)
    {
        return set(&mut rules.both, (group(&c, 1).into(), group(&c, 2).into()));
    }
    if let Some(c) = re!(
        r"(?i-u)^an? (\w+) with (?:more than one|several|multiple|two or more) rows? pays the (?:sum|total) of (?:their|its|his or her|those|all their) rows$"
    )
    .captures(text)
    {
        return set(&mut rules.summed, group(&c, 1).into());
    }
    if let Some(c) = re!(
        r"(?i-u)^if an? (\w+)'s (?:(\w+) )?total (?:comes to|is|falls|works out at|comes out at) (?:less than|below|under) \$(\d+(?:\.\d+)?),? bill (?:exactly |them |a flat )*\$(\d+(?:\.\d+)?) instead$"
    )
    .captures(text)
    {
        let floor = dec(group(&c, 3))?;
        if dec(group(&c, 4))? != floor {
            return None;
        }
        return set(&mut rules.least, (group(&c, 1).into(), group(&c, 2).into(), floor));
    }
    let c = re!(r"(?i-u)^monthly rates(?: are)?:? ([ -~]+)$").captures(text)?;
    let mut rates = Vec::new();
    for item in list(group(&c, 1)) {
        let pair = re!(r"(?-u)^(\w+) \$(\d+(?:\.\d+)?)$").captures(item)?;
        if rates.iter().any(|(k, _)| k == group(&pair, 1)) {
            return None;
        }
        rates.push((group(&pair, 1).to_string(), dec(group(&pair, 2))?));
    }
    set(&mut rules.rates, rates)
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("JSON object") || !task.contains("days held") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if sentence.ask {
            return None;
        }
        if read(&sentence.text, &mut rules).is_none()
            && !(i == 0 && intro(sentence, &taken(&[&table])))
        {
            return None;
        }
    }
    let (named, days) = rules.month?;
    let (plan_word, divisor) = rules.charge?;
    let (first_word, last_word) = rules.both?;
    let (who, form_month) = rules.form?;
    let rates = rules.rates?;
    // The month length must be a real one, and the divisor must be that length.
    let real = match month(&named)? {
        2 => days == 28 || days == 29,
        m => super::exact::month_days(2001, m) == Some(days),
    };
    let same_month = |m: &str| m.is_empty() || m.eq_ignore_ascii_case(&named);
    if !real || divisor != days || !same_month(&form_month) {
        return None;
    }
    let (member, plan) = (table.col(&who)?, table.col(&plan_word)?);
    let (first, last) = (table.col(&first_word)?, table.col(&last_word)?);
    if member == plan || first == last {
        return None;
    }
    let floor = match &rules.least {
        Some((word, m, floor)) if same_word(word, &who) && same_month(m) => Some(*floor),
        Some(_) => return None,
        None => None,
    };
    let mut names: Vec<&str> = Vec::new();
    let mut sums: Vec<i128> = Vec::new();
    for row in &table.rows {
        let (from, to) = (whole(cell(row, first))?, whole(cell(row, last))?);
        if from < 1 || to < from || to > days {
            return None;
        }
        let key = cell(row, plan);
        let (_, rate) = rates.iter().find(|(k, _)| k == key)?;
        let name = cell(row, member);
        if name.is_empty() {
            return None;
        }
        let amount = rate.checked_mul(to - from + 1)?;
        match names.iter().position(|n| *n == name) {
            Some(at) => {
                // Several rows for one member need the rule that says to add them.
                if !rules.summed.as_ref().is_some_and(|w| same_word(w, &who)) {
                    return None;
                }
                let slot = sums.get_mut(at)?;
                *slot = slot.checked_add(amount)?;
            }
            None => {
                names.push(name);
                sums.push(amount);
            }
        }
    }
    let mut out = serde_json::Map::new();
    for (name, sum) in names.iter().zip(sums) {
        // No rounding is stated, so a bill must come to whole cents by itself.
        if sum.checked_mul(100)? % (UNIT * divisor) != 0 {
            return None;
        }
        let mut bill = sum / divisor;
        if let Some(floor) = floor {
            bill = bill.max(floor);
        }
        out.insert((*name).to_string(), serde_json::from_str(&show(bill)).ok()?);
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
