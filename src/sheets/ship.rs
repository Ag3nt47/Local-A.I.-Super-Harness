//! A shipping bill from zone rates, a weight allowance, a multiplier and a free rule.

use super::exact::{count, dec, money, UNIT};
use super::filter::{bounds, compare, Cmp};
use super::lex::{each, idle, money_form, money_reply, totals, Hit, Named, Sent};
use super::text::{cell, flag, same_word, set, table, Doc, Table};

#[derive(Clone)]
struct Extra {
    threshold: Option<i128>,
    /// A started unit is charged as a whole one.
    parts_count: bool,
    /// Rates by zone, or one flat rate.
    rates: Vec<(String, i128)>,
    flat: Option<i128>,
    rule: Option<u32>,
}

#[derive(Clone)]
enum Lit {
    Flag(usize, bool),
    Zone(Vec<String>, bool),
}

#[derive(Clone)]
struct Free {
    col: usize,
    cmp: Cmp,
    least: i128,
    /// What else must hold, joined by "and" (all) or "or" (any).
    lits: Vec<Lit>,
    any: bool,
    /// The conditions say when the order does not go free.
    unless: bool,
}

/// Each zone's base price, and the list number of the rule when it has one.
type Base = (Vec<(String, i128)>, Option<u32>);

/// The flag column, the factor, and the two rules it says it multiplies.
type Express = (usize, i128, Option<(u32, u32)>);

#[derive(Clone, Default)]
struct Rules {
    base: Option<Base>,
    covers: Option<i128>,
    unit: Option<String>,
    extra: Option<Extra>,
    /// (flag column, multiplier, rule numbers it names)
    express: Option<Express>,
    free: Option<Free>,
    summed: bool,
    form: bool,
    /// How many rules the wording says there are.
    stated: Option<i128>,
}

struct Sheet<'a> {
    table: Table<'a>,
    zone: usize,
    keys: Vec<&'a str>,
}

fn amount_of_weight() -> &'static regex::Regex {
    re!(
        r"(?-u)\b(\d+(?:\.\d+)?) ?(kg|kgs|kilograms?|kilos?|lbs?|pounds?|grams?|ounces?|oz|tonnes?|tons?|litres?|liters?)\b"
    )
}

/// Words of the sentence that are zone names, written as in the data.
fn zones_in(sent: &Sent, sheet: &Sheet, from: usize, to: usize) -> Vec<usize> {
    (0..sent.len())
        .filter(|&i| {
            sent.free(i)
                && (from..to).contains(&sent.at(i))
                && sheet.keys.contains(&sent.raw_word(i))
        })
        .collect()
}

fn base(sent: &mut Sent, sheet: &Sheet, rules: &mut Rules) -> Option<()> {
    let prices = sent.takes(re!(r"(?-u)\$(\d+(?:\.\d+)?)"));
    // Each price sits next to its zone: "A $5.00, B $7.50" or "$5.00 for A,
    // $7.50 for B". One way must hold for every price.
    let before = |price: &Hit| {
        let mut at = sent.word_from(price.from);
        while at > 0 && matches!(sent.word(at - 1), "is" | "at" | "costs" | "pays") {
            at -= 1;
        }
        let at = at.checked_sub(1)?;
        sheet.keys.contains(&sent.raw_word(at)).then_some(at)
    };
    let ends = sent.text().len();
    let after = |k: usize, price: &Hit| {
        let to = prices.get(k + 1).map_or(ends, |p| p.from);
        match zones_in(sent, sheet, price.to, to)[..] {
            [at] => Some(at),
            _ => None,
        }
    };
    let places: Vec<usize> = match prices.iter().map(before).collect::<Option<Vec<usize>>>() {
        Some(places) => places,
        None => prices
            .iter()
            .enumerate()
            .map(|(k, p)| after(k, p))
            .collect::<Option<_>>()?,
    };
    let mut listed: Vec<(String, i128)> = Vec::new();
    for (price, &at) in prices.iter().zip(&places) {
        let key = sent.raw_word(at);
        if listed.iter().any(|(k, _)| k == key) {
            return None;
        }
        listed.push((key.to_string(), dec(sent.low(price, 1))?));
        sent.mark_words(at, at + 1);
    }
    for named in sent.columns(&sheet.table) {
        sent.mark_named(&named);
    }
    if listed.len() != sheet.keys.len() || !sent.clean(&[], &[]) {
        return None;
    }
    set(&mut rules.base, (listed, sent.rule))
}

fn extra(sent: &mut Sent, sheet: &Sheet, rules: &mut Rules) -> Option<()> {
    let prices = sent.takes(re!(r"(?-u)\$(\d+(?:\.\d+)?)"));
    let ends = sent.text().len();
    let mut rates: Vec<(String, i128)> = Vec::new();
    let mut flat = None;
    for (k, price) in prices.iter().enumerate() {
        let to = prices.get(k + 1).map_or(ends, |p| p.from);
        let rate = dec(sent.low(price, 1))?;
        let named = zones_in(sent, sheet, price.to, to);
        if named.is_empty() && prices.len() == 1 {
            flat = Some(rate);
        } else if named.is_empty() {
            return None;
        }
        for i in named {
            let key = sent.raw_word(i);
            if rates.iter().any(|(k, _)| k == key) {
                return None;
            }
            rates.push((key.to_string(), rate));
            sent.mark_words(i, i + 1);
        }
    }
    if flat.is_none() && rates.len() != sheet.keys.len() {
        return None;
    }
    // The weight the extra charge starts from, said one way or two.
    let mut starts: Vec<i128> = Vec::new();
    for hit in sent.takes(re!(
        r"(?-u)\b(?:above|over|beyond|past|after|more than|exceeding|first|up to)(?: the)?(?: first)? (\d+(?:\.\d+)?) ?(?:kg|kgs|kilograms?|kilos?|lbs?|pounds?|grams?|ounces?|oz|tonnes?|tons?|litres?|liters?)\b"
    )) {
        starts.push(dec(sent.low(&hit, 1))?);
    }
    let threshold = starts.first().copied();
    if starts.iter().any(|s| Some(*s) != threshold) {
        return None;
    }
    let parts_count = !sent
        .takes(re!(
            r"(?-u)\b(?:or )?(?:any )?(?:part|fraction|portion)(?: of (?:a|an|one|a single)(?: (?:kg|kgs|kilograms?|kilos?|lbs?|pounds?|grams?|ounces?|oz|tonnes?|tons?|litres?|liters?))?| thereof)?\b|\brounded up\b"
        ))
        .is_empty();
    // The charge is for each unit: the unit word must follow "each" or "every".
    let per = sent.take(re!(
        r"(?-u)\b(?:each|every|per)(?: extra| additional| further| added| whole| full)? (kg|kgs|kilograms?|kilos?|lbs?|pounds?|grams?|ounces?|oz|tonnes?|tons?|litres?|liters?)\b"
    ))?;
    let unit = sent.low(&per, 1).to_string();
    sent.takes(re!(
        r"(?-u)\b(?:extra|additional|further|beyond that|above that|over that)\b"
    ));
    for named in sent.columns(&sheet.table) {
        sent.mark_named(&named);
    }
    if !sent.clean(&[], &[]) {
        return None;
    }
    rules.unit.get_or_insert(unit);
    set(
        &mut rules.extra,
        Extra {
            threshold,
            parts_count,
            rates,
            flat,
            rule: sent.rule,
        },
    )
}

fn free(sent: &mut Sent, sheet: &Sheet, cols: &[Named], rules: &mut Rules) -> Option<()> {
    let table = &sheet.table;
    let cue = sent.take(re!(
        r"(?-u)\b(?:for )?free\b|\bno (?:shipping |delivery |postage )?(?:charge|cost|fee)\b|\bwaived\b|\bcosts? nothing\b"
    ))?;
    let limits = bounds(sent)?;
    let [(_, cmp, least)] = limits[..] else {
        return None;
    };
    if !matches!(cmp, Cmp::Ge | Cmp::Gt) {
        return None;
    }
    // The worth of the goods: a figure column that is not the weight.
    let figures: Vec<usize> = (1..table.head.len())
        .filter(|&c| table.is_number(c) && !table.is_flag(c) && Some(c) != weight_col(table, None))
        .collect();
    let named: Vec<usize> = cols
        .iter()
        .map(|n| n.col)
        .filter(|c| figures.contains(c))
        .collect();
    let col = match (&named[..], &figures[..]) {
        ([one], _) => *one,
        ([], [one]) => {
            // Named loosely: every word of the header appears somewhere.
            let head = table.head.get(*one)?;
            for part in head.split(' ') {
                let at =
                    (0..sent.len()).find(|&i| sent.free(i) && same_word(part, sent.word(i)))?;
                sent.mark_words(at, at + 1);
            }
            *one
        }
        _ => return None,
    };
    // Conditions follow "only if" (all must hold) or "unless" (none may).
    let after = |hit: &super::lex::Hit| hit.from > cue.from;
    let unless = sent
        .spots(re!(
            r"(?-u)\b(?:unless|except (?:when|if|where|for)|but not (?:if|when|where|for)|excluding)\b"
        ))
        .into_iter()
        .find(after);
    let mut onlys = sent
        .spots(re!(
            r"(?-u)\b(?:but )?(?:only if|only when|provided(?: that)?|as long as|so long as|if|when)\b"
        ))
        .into_iter()
        .filter(after);
    let only = onlys.next();
    // "free when A, provided B": a second such word adds to the first, as long
    // as it opens a fresh clause.
    for more in onlys {
        let fresh = sent
            .text()
            .get(..more.from)
            .is_some_and(|t| t.trim_end().ends_with([',', ';']) || t.ends_with(" and "));
        if !fresh || unless.is_some() {
            return None;
        }
        sent.mark(more.from, more.to);
    }
    let (tail, unless) = match (&unless, &only) {
        (Some(hit), None) => (Some(hit), true),
        (None, Some(hit)) => (Some(hit), false),
        (None, None) => (None, false),
        _ => return None,
    };
    let mut lits: Vec<(usize, usize, Lit)> = Vec::new();
    // A flag or a zone anywhere else in the sentence would be a condition unread.
    let tail_from = tail.map_or(sent.text().len(), |t| t.to);
    if cols
        .iter()
        .any(|n| table.is_flag(n.col) && sent.at(n.first) < tail_from)
        || !zones_in(sent, sheet, 0, tail_from).is_empty()
    {
        return None;
    }
    if let Some(tail) = tail {
        sent.mark(tail.from, tail.to);
        let ends = sent.text().len();
        // A denial counts for the condition it stands just before, and is then used up.
        let denied = |first: usize, sent: &mut Sent| {
            let at = (first.saturating_sub(3)..first).find(|&i| {
                sent.at(i) >= tail.to
                    && sent.free(i)
                    && matches!(sent.word(i), "not" | "non" | "isn't" | "outside")
            });
            if let Some(i) = at {
                sent.mark_words(i, i + 1);
            }
            at.is_some()
        };
        for n in cols.iter().filter(|n| table.is_flag(n.col)) {
            lits.push((n.first, n.end, Lit::Flag(n.col, !denied(n.first, sent))));
        }
        let zones = zones_in(sent, sheet, tail.to, ends);
        if let (Some(first), Some(last)) = (zones.first(), zones.last()) {
            // Zone names side by side make one condition: "in zone A or B".
            let joined = (*first..=*last).all(|i| {
                zones.contains(&i)
                    || matches!(sent.word(i), "or" | "and" | "the" | "zone" | "zones")
            });
            if !joined {
                return None;
            }
            let keys = zones
                .iter()
                .map(|&i| sent.raw_word(i).to_string())
                .collect();
            lits.push((*first, *last + 1, Lit::Zone(keys, !denied(*first, sent))));
            sent.mark_words(*first, *last + 1);
        }
        if lits.is_empty() {
            return None;
        }
    }
    lits.sort_by_key(|l| l.0);
    let mut joins = Vec::new();
    for pair in lits.windows(2) {
        let [a, b] = pair else { return None };
        let between: Vec<usize> = (a.1..b.0)
            .filter(|&i| matches!(sent.word(i), "and" | "or" | "nor" | "but"))
            .collect();
        let [joint] = between[..] else { return None };
        joins.push(sent.word(joint) == "or");
        if !matches!(sent.word(joint), "and" | "or") {
            return None;
        }
    }
    let any = joins.first().copied().unwrap_or(false);
    if joins.iter().any(|j| *j != any) {
        return None;
    }
    for named in cols {
        sent.mark_named(named);
    }
    if !sent.clean(&["when", "if", "whenever"], &[]) {
        return None;
    }
    set(
        &mut rules.free,
        Free {
            col,
            cmp,
            least,
            lits: lits.into_iter().map(|l| l.2).collect(),
            any,
            unless,
        },
    )
}

fn read(sent: &mut Sent, sheet: &Sheet, rules: &mut Rules) -> Option<()> {
    let table = &sheet.table;
    let cols: Vec<Named> = sent.columns(table);
    let flags: Vec<&Named> = cols.iter().filter(|n| table.is_flag(n.col)).collect();
    if sent.ask {
        if !totals(sent) || !flags.is_empty() {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
        }
        rules.summed = true;
        return sent.clean(&["much"], &[]).then_some(());
    }
    if money_form(sent) && sent.rule.is_none() {
        money_reply(sent)?;
        rules.summed |= totals(sent);
        return (!std::mem::replace(&mut rules.form, true)).then_some(());
    }
    if sent.has(re!(r"(?-u)\bfree\b|\bwaived\b|\bno (?:shipping |delivery |postage )?(?:charge|cost|fee)\b|\bnothing\b")) {
        return free(sent, sheet, &cols, rules);
    }
    let prices = sent.spots(re!(r"(?-u)\$(\d+(?:\.\d+)?)"));
    if !prices.is_empty() {
        let per_unit = re!(
            r"(?-u)\b(?:each|every|per)(?: extra| additional| further| added| whole| full)? (?:kg|kgs|kilograms?|kilos?|lbs?|pounds?|grams?|ounces?|oz|tonnes?|tons?|litres?|liters?)\b"
        );
        if sent.has(amount_of_weight()) || sent.has(per_unit) {
            return extra(sent, sheet, rules);
        }
        return base(sent, sheet, rules);
    }
    if let [marked] = flags[..] {
        // A dearer service: so many times the ordinary charge.
        let factor = match sent.take(re!(
            r"(?-u)\b(\d+(?:\.\d+)?) times\b|\b(\d+(?:\.\d+)?)x\b|\bmultiplied by (\d+(?:\.\d+)?)\b"
        )) {
            Some(hit) => (1..=3).find_map(|g| dec(sent.low(&hit, g)))?,
            None => {
                let word = sent.take(re!(r"(?-u)\b(double|twice|triple)\b"))?;
                if sent.low(&word, 1) == "triple" {
                    3 * UNIT
                } else {
                    2 * UNIT
                }
            }
        };
        let named = match sent.take(re!(
            r"(?-u)\brules? (\d+) (?:and|plus|&|\+) (?:rule )?(\d+)\b"
        )) {
            Some(hit) => Some((
                sent.low(&hit, 1).parse().ok()?,
                sent.low(&hit, 2).parse().ok()?,
            )),
            None => {
                // Without rule numbers it must be plain that the whole charge is meant.
                sent.take(re!(
                    r"(?-u)\b(?:normal|standard|usual|ordinary|regular|full|whole|combined|total|basic and extra|base and extra)\b"
                ))?;
                None
            }
        };
        sent.mark_named(marked);
        for named in cols.iter().filter(|n| n.col == 0) {
            sent.mark_named(named);
        }
        if cols.iter().any(|n| n.col != 0 && n.col != marked.col)
            || !sent.clean(&["combined", "together", "both", "whole", "total"], &[])
        {
            return None;
        }
        return set(&mut rules.express, (marked.col, factor, named));
    }
    if let Some(hit) = sent.take(amount_of_weight()) {
        // What the base charge already pays for.
        sent.take(re!(
            r"(?-u)\b(?:covers?|includes?|included|pays for|is for|allows?)\b"
        ))?;
        sent.takes(re!(r"(?-u)\b(?:the first|first|up to)\b"));
        rules.unit.get_or_insert(sent.low(&hit, 2).to_string());
        if !sent.clean(&[], &[]) {
            return None;
        }
        return set(&mut rules.covers, dec(sent.low(&hit, 1))?);
    }
    if totals(sent) && flags.is_empty() {
        for named in &cols {
            sent.mark_named(named);
        }
        // "The four rules": the count is checked once every sentence is read.
        if let Some(hit) = sent.spot(re!(r"(?-u)\b(\w+) rules\b")) {
            if let Some(stated) = count(sent.low(&hit, 1)) {
                sent.mark(hit.from, hit.to);
                set(&mut rules.stated, stated)?;
            }
        }
        rules.summed = true;
        return sent.clean(&[], &[]).then_some(());
    }
    None
}

/// The weight column is the one figure column named for weight or for the unit.
fn weight_col(table: &Table, unit: Option<&str>) -> Option<usize> {
    let weighty = |w: &str| {
        matches!(
            w,
            "weight" | "mass" | "kg" | "kgs" | "kilograms" | "kilos" | "lb" | "lbs"
        ) || unit.is_some_and(|u| same_word(w, u))
    };
    let mut hits = (1..table.head.len()).filter(|&c| {
        table.is_number(c)
            && !table.is_flag(c)
            && table.head.get(c).is_some_and(|h| h.split(' ').any(weighty))
    });
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains('$') || !task.contains("ecimal") {
        return None;
    }
    let table = table(block)?;
    // The zone column: words, each of which the wording names.
    let prose: Vec<&str> = doc
        .prose
        .iter()
        .flat_map(|s| s.text.split(|c: char| !c.is_ascii_alphanumeric()))
        .collect();
    let mut zones = Vec::new();
    for col in 1..table.head.len() {
        let mut keys: Vec<&str> = Vec::new();
        for v in table.cells(col) {
            if !keys.contains(&v) {
                keys.push(v);
            }
        }
        let plain = |k: &&str| {
            !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric()) && prose.contains(k)
        };
        if !table.is_number(col) && !table.is_flag(col) && keys.iter().all(plain) {
            zones.push((col, keys));
        }
    }
    let [(zone, keys)] = &zones[..] else {
        return None;
    };
    let sheet = Sheet {
        table,
        zone: *zone,
        keys: keys.clone(),
    };
    let table = &sheet.table;
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &sheet, rules),
        |sent, first| idle(sent, keys, &[table], first, &[]),
    )?;
    let numbered = doc.prose.iter().filter_map(|s| s.rule).max().unwrap_or(0);
    if rules
        .stated
        .is_some_and(|n| u32::try_from(n) != Ok(numbered))
    {
        return None;
    }
    let (base, base_rule) = rules.base?;
    let extra = rules.extra?;
    // The extra charge starts where the base charge stops covering.
    let allowance = match (rules.covers, extra.threshold) {
        (Some(a), Some(b)) if a == b => a,
        (Some(a), None) | (None, Some(a)) => a,
        _ => return None,
    };
    if !rules.summed || !rules.form {
        return None;
    }
    let weight = weight_col(table, rules.unit.as_deref())?;
    if let Some((_, factor, named)) = &rules.express {
        let agrees = named.is_none_or(|(a, b)| {
            base_rule != extra.rule
                && ((Some(a), Some(b)) == (base_rule, extra.rule)
                    || (Some(b), Some(a)) == (base_rule, extra.rule))
        });
        if !agrees || *factor < UNIT {
            return None;
        }
    }
    if rules.free.as_ref().is_some_and(|f| f.col == weight) {
        return None;
    }
    let mut total = 0i128;
    for row in &table.rows {
        let key = cell(row, sheet.zone);
        let (_, base_rate) = base.iter().find(|(k, _)| k == key)?;
        let over = dec(cell(row, weight))? - allowance;
        let steps = if over <= 0 {
            0
        } else if extra.parts_count {
            (over + UNIT - 1) / UNIT
        } else if over % UNIT == 0 {
            over / UNIT
        } else {
            // A part unit with no rule for it could be charged either way.
            return None;
        };
        let rate = match extra.flat {
            Some(rate) => rate,
            None => extra.rates.iter().find(|(k, _)| k == key)?.1,
        };
        let plain = base_rate.checked_add(steps.checked_mul(rate)?)?;
        let fast = match rules.express {
            Some((col, factor, _)) if flag(cell(row, col))? => factor,
            _ => UNIT,
        };
        let mut charge = plain.checked_mul(fast)?;
        if let Some(free) = &rules.free {
            let mut holds = Vec::new();
            for lit in &free.lits {
                holds.push(match lit {
                    Lit::Flag(col, want) => flag(cell(row, *col))? == *want,
                    Lit::Zone(keys, want) => keys.iter().any(|k| k == key) == *want,
                });
            }
            let met = if holds.is_empty() {
                !free.unless
            } else if free.any {
                holds.iter().any(|h| *h)
            } else {
                holds.iter().all(|h| *h)
            };
            if compare(dec(cell(row, free.col))?, free.cmp, free.least) && met != free.unless {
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
