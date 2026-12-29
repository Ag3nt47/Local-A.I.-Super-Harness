//! A shipping bill from zone rates, a weight allowance, a multiplier and a free rule.

use super::exact::{dec, money, UNIT};
use super::text::{
    cell, context, flag, group, intro, list, money_form, reply, same_word, set, table, taken,
    tokens, Doc, Table,
};

/// (zone column word, rates by zone, rule number)
type Base = (String, Vec<(String, i128)>, Option<u32>);
/// (flag column, multiplier, rule numbers it names)
type Express = (String, i128, Option<(u32, u32)>);

struct Extra {
    unit: String,
    /// A started unit is charged as a whole one.
    parts_count: bool,
    threshold: i128,
    /// Rates by zone, or one flat rate, and the word used for "zone".
    rates: Vec<(String, i128)>,
    flat: Option<i128>,
    zone_word: Option<String>,
    rule: Option<u32>,
}

struct Free {
    column: String,
    least: i128,
    strict: bool,
    /// (flag column, wanted value)
    flags: Vec<(String, bool)>,
    zones: Option<Vec<String>>,
}

#[derive(Default)]
struct Rules {
    base: Option<Base>,
    /// (allowance, unit)
    covers: Option<(i128, String)>,
    extra: Option<Extra>,
    express: Option<Express>,
    free: Option<Free>,
    summed: bool,
    form: bool,
}

type ZoneRates = (Vec<(String, i128)>, Option<i128>, Option<String>);

fn zone_rates(tail: &str) -> Option<ZoneRates> {
    if let Some(c) = re!(r"(?-u)^\$(\d+(?:\.\d+)?)$").captures(tail) {
        return Some((Vec::new(), Some(dec(group(&c, 1))?), None));
    }
    // "$1.50 in zones A and B and $2.00 in zone C": the pieces must tile the text.
    let mut rates = Vec::new();
    let mut end = 0;
    let mut word: Option<String> = None;
    for c in re!(r"(?-u)\$(\d+(?:\.\d+)?) in (\w+) ([ -#%-~]+)").captures_iter(tail) {
        let all = c.get(0)?;
        if all.start() != end || word.as_ref().is_some_and(|w| !same_word(w, group(&c, 2))) {
            return None;
        }
        word = Some(group(&c, 2).to_string());
        end = all.end();
        let rate = dec(group(&c, 1))?;
        let keys = group(&c, 3).trim().trim_end_matches(',').trim();
        let keys = keys.strip_suffix(" and").unwrap_or(keys);
        for key in list(keys) {
            if !key.bytes().all(|b| b.is_ascii_alphanumeric())
                || rates.iter().any(|(k, _)| k == key)
            {
                return None;
            }
            rates.push((key.to_string(), rate));
        }
    }
    (end == tail.len() && !rates.is_empty()).then_some((rates, None, word))
}

fn read(text: &str, rule: Option<u32>, ask: bool, context: &str, rules: &mut Rules) -> Option<()> {
    if ask {
        let asked = !rules.summed
            && re!(r"(?i-u)^what is the total (?:\w+ )?(?:charge|bill|cost)(?: for (?:all )?(?:these|the|today's) \w+)?$")
                .is_match(text);
        rules.summed = asked;
        return asked.then_some(());
    }
    if let Some(rest) = reply(text) {
        rules.form = !rules.form && money_form(rest, context);
        return rules.form.then_some(());
    }
    if re!(
        r"(?i-u)^apply (?:these|the following|the) rules to (?:each|every) \w+,? (?:and )?then (?:add everything up|add them all up|add it all up|sum the (?:results|charges)|total them|add up the charges|add the charges up)$"
    )
    .is_match(text)
    {
        rules.summed = true;
        return Some(());
    }
    if let Some(c) =
        re!(r"(?i-u)^base (?:charge|rate|fee|price|cost) by (\w+): ([ -~]+)$").captures(text)
    {
        let mut rates = Vec::new();
        for item in list(group(&c, 2)) {
            let pair = re!(r"(?-u)^(\w+) \$(\d+(?:\.\d+)?)$").captures(item)?;
            if rates.iter().any(|(k, _)| k == group(&pair, 1)) {
                return None;
            }
            rates.push((group(&pair, 1).to_string(), dec(group(&pair, 2))?));
        }
        return set(&mut rules.base, (group(&c, 1).into(), rates, rule));
    }
    if let Some(c) = re!(
        r"(?i-u)^the base(?: charge| rate| fee)? covers (?:the first|up to) (\d+(?:\.\d+)?) (\w+)$"
    )
    .captures(text)
    {
        return set(&mut rules.covers, (dec(group(&c, 1))?, group(&c, 2).into()));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:every|each) (?:extra|additional|further) (\w+)(,? or (?:any )?part of an? \w+,?|,? or part thereof,?)? (?:above|over|beyond|past) (\d+(?:\.\d+)?) \w+ costs ([ -~]+)$"
    )
    .captures(text)
    {
        let (rates, flat, zone_word) = zone_rates(group(&c, 4))?;
        let found = Extra {
            unit: group(&c, 1).into(),
            parts_count: c.get(2).is_some(),
            threshold: dec(group(&c, 3))?,
            rates,
            flat,
            zone_word,
            rule,
        };
        return set(&mut rules.extra, found);
    }
    if let Some(c) = re!(
        r"(?i-u)^(\w+) \w+ (?:pay|are charged|cost) (\d+(?:\.\d+)?) times (?:the sum of rules (\d+) and (\d+)|the (?:normal|standard|usual|ordinary) (?:charge|rate|amount)|the sum of the base(?: charge)? and (?:the )?extra(?:-weight| weight)? charges?)$"
    )
    .captures(text)
    {
        let named = match (c.get(3), c.get(4)) {
            (Some(a), Some(b)) => Some((a.as_str().parse().ok()?, b.as_str().parse().ok()?)),
            _ => None,
        };
        return set(&mut rules.express, (group(&c, 1).into(), dec(group(&c, 2))?, named));
    }
    let c = re!(
        r"(?i-u)^an? \w+ with (?:a |an )?([\w ]+?) of (?:\$(\d+(?:\.\d+)?) or (?:more|above|over)|at least \$(\d+(?:\.\d+)?)|(?:more than|over) \$(\d+(?:\.\d+)?)) (?:ships|is shipped|goes|travels|is sent|is delivered) (?:for )?free(?:,? but only if ([ -~]+))?$"
    )
    .captures(text)?;
    let least = dec(c.get(2).or(c.get(3)).or(c.get(4))?.as_str())?;
    let mut free = Free {
        column: group(&c, 1).into(),
        least,
        strict: c.get(4).is_some(),
        flags: Vec::new(),
        zones: None,
    };
    for part in group(&c, 5).split(" and ").filter(|p| !p.is_empty()) {
        if let Some(p) = re!(r"(?i-u)^(?:it )?is in (\w+) ([ -~]+)$").captures(part) {
            let keys = list(group(&p, 2));
            if !keys
                .iter()
                .all(|k| k.bytes().all(|b| b.is_ascii_alphanumeric()))
            {
                return None;
            }
            // The zone word is checked against the base rule once all rules are read.
            let mut zones = vec![group(&p, 1).to_string()];
            zones.extend(keys.iter().map(|k| k.to_string()));
            set(&mut free.zones, zones)?;
        } else {
            let p = re!(r"(?i-u)^(?:it )?is (not )?(\w+)$").captures(part)?;
            free.flags.push((group(&p, 2).into(), p.get(1).is_none()));
        }
    }
    set(&mut rules.free, free)
}

/// The weight column is the one numeric column named for weight or for the unit.
fn weight_col(table: &Table, unit: &str) -> Option<usize> {
    let mut hits = (0..table.head.len()).filter(|&c| {
        table.is_number(c)
            && table
                .head
                .get(c)
                .is_some_and(|h| tokens(h).any(|w| w == "weight" || same_word(w, unit)))
    });
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("ase ") || !task.contains("covers") || !task.contains('$') {
        return None;
    }
    let table = table(block)?;
    let context = context(doc);
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if read(
            &sentence.text,
            sentence.rule,
            sentence.ask,
            &context,
            &mut rules,
        )
        .is_none()
            && !(i == 0 && intro(sentence, &taken(&[&table])))
        {
            return None;
        }
    }
    let (zone_word, base, base_rule) = rules.base?;
    let (allowance, unit) = rules.covers?;
    let Extra {
        unit: extra_unit,
        parts_count,
        threshold,
        rates: extra,
        flat,
        zone_word: extra_zone,
        rule: extra_rule,
    } = rules.extra?;
    if !rules.summed || !rules.form || threshold != allowance || !same_word(&unit, &extra_unit) {
        return None;
    }
    if extra_zone.is_some_and(|w| !same_word(&w, &zone_word)) {
        return None;
    }
    let zone = table.col(&zone_word)?;
    let weight = weight_col(&table, &unit)?;
    // Every zone with a base rate needs exactly one extra rate, and the reverse.
    if flat.is_none()
        && (extra.len() != base.len()
            || !base.iter().all(|(k, _)| extra.iter().any(|(e, _)| e == k)))
    {
        return None;
    }
    let express = match &rules.express {
        Some((word, factor, named)) => {
            let col = table.col(word)?;
            let agrees = named.is_none_or(|(a, b)| {
                (Some(a), Some(b)) == (base_rule, extra_rule)
                    || (Some(b), Some(a)) == (base_rule, extra_rule)
            });
            if !table.is_flag(col) || !agrees || base_rule == extra_rule && named.is_some() {
                return None;
            }
            Some((col, *factor))
        }
        None => None,
    };
    let free = match &rules.free {
        Some(f) => {
            let col = table.col(&f.column)?;
            let mut flags = Vec::new();
            for (word, want) in &f.flags {
                let c = table.col(word)?;
                if !table.is_flag(c) {
                    return None;
                }
                flags.push((c, *want));
            }
            let zones = match &f.zones {
                Some(z) => {
                    let (word, keys) = z.split_first()?;
                    if !same_word(word, &zone_word)
                        || !keys.iter().all(|k| base.iter().any(|(b, _)| b == k))
                    {
                        return None;
                    }
                    Some(keys)
                }
                None => None,
            };
            Some((col, f.least, f.strict, flags, zones))
        }
        None => None,
    };
    let mut total = 0i128;
    for row in &table.rows {
        let key = cell(row, zone);
        let (_, base_rate) = base.iter().find(|(k, _)| k == key)?;
        let over = dec(cell(row, weight))? - allowance;
        let steps = if over <= 0 {
            0
        } else if parts_count {
            (over + UNIT - 1) / UNIT
        } else if over % UNIT == 0 {
            over / UNIT
        } else {
            // A part unit with no rule for it could be charged either way.
            return None;
        };
        let rate = match flat {
            Some(rate) => rate,
            None => extra.iter().find(|(k, _)| k == key)?.1,
        };
        let plain = base_rate.checked_add(steps.checked_mul(rate)?)?;
        let fast = match express {
            Some((col, factor)) if flag(cell(row, col))? => factor,
            _ => UNIT,
        };
        let mut charge = plain.checked_mul(fast)?;
        if let Some((col, least, strict, flags, zones)) = &free {
            let value = dec(cell(row, *col))?;
            let mut waived = if *strict {
                value > *least
            } else {
                value >= *least
            };
            for (c, want) in flags {
                waived &= flag(cell(row, *c))? == *want;
            }
            if let Some(keys) = zones {
                waived &= keys.iter().any(|k| k == key);
            }
            if waived {
                charge = 0;
            }
        }
        if charge % (UNIT * UNIT / 100) != 0 {
            return None;
        }
        total = total.checked_add(charge)?;
    }
    money(total, UNIT * UNIT / 100)
}
