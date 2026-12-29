//! Weighted means per group, with a row filter, rounding and a best group.

use super::exact::{count, dec, fixed, round, whole, UNIT};
use super::filter::{filter, Filter};
use super::lex::{each, idle, Named, Sent};
use super::text::{cell, same_word, set, table, Doc, Table};

#[derive(Clone, Default)]
struct Rules {
    /// The column the mean is weighted by.
    weight: Option<usize>,
    filters: Vec<Filter>,
    places: Option<u32>,
    /// The top of the scale the scores are given on, when stated.
    scale: Option<i128>,
    /// (group column, highest wanted)
    ask: Option<(usize, bool)>,
    /// (group column, decimals in the sample)
    form: Option<(usize, u32)>,
}

fn figures(table: &Table) -> Vec<usize> {
    (1..table.head.len())
        .filter(|&c| table.is_number(c) && !table.is_flag(c))
        .collect()
}

/// How a weighted mean is described: the weight is what the sum is divided by.
fn defined(sent: &mut Sent, table: &Table, rules: &mut Rules) -> Option<()> {
    let cols: Vec<Named> = sent.columns(table);
    let numeric: Vec<&Named> = cols
        .iter()
        .filter(|n| figures(table).contains(&n.col))
        .collect();
    let mut weights: Vec<usize> = Vec::new();
    for i in 0..sent.len() {
        let next = |from: usize, reach: usize| {
            numeric
                .iter()
                .find(|n| n.first >= from && n.first <= from + reach)
                .map(|n| n.col)
        };
        match sent.word(i) {
            // "response-weighted" or "weighted by the number of responses"
            "weighted" => {
                let before = numeric
                    .iter()
                    .find(|n| n.end == i && sent.gap(i) == "-")
                    .map(|n| n.col);
                let after = (sent.word(i + 1) == "by").then(|| next(i + 2, 3)).flatten();
                weights.push(before.or(after)?);
            }
            "divide" | "divided" | "dividing" | "divides" => {
                if sent.word(i + 1) != "by" {
                    return None;
                }
                weights.push(next(i + 2, 5)?);
            }
            _ => {}
        }
    }
    let (first, rest) = weights.split_first()?;
    if rest.iter().any(|w| w != first) {
        return None;
    }
    // A sum that is spelt out must end in a division, and never in a product
    // with the total: that would be some other figure.
    let product = re!(r"(?-u)\b(?:multipl\w+|times)\b");
    let by_total = re!(
        r"(?-u)\b(?:multipl\w+|times)(?: by)?(?: the| its| each| that)?(?: [a-z]+'s)? (?:total|sum|overall)\b"
    );
    if sent.has(by_total) || sent.has(product) && !sent.has(re!(r"(?-u)\bdivid\w+\b")) {
        return None;
    }
    for named in &cols {
        sent.mark_named(named);
    }
    sent.takes(re!(
        r"(?-u)\b(?:weighted|mean|average|times|multipl\w+|divid\w+|count|counts|then|each|every)\b"
    ));
    if !sent.clean(&["but"], &[]) {
        return None;
    }
    set(&mut rules.weight, *first)
}

fn read(sent: &mut Sent, table: &Table, rules: &mut Rules) -> Option<()> {
    let wordy = |c: usize| c != 0 && !table.is_number(c) && !table.is_flag(c);
    // A question, or an order that asks the same: "tell me which site is highest".
    let orders = re!(
        r"(?-u)\b(?:tell me|tell us|say|report|name|state|find|identify|show|work out|decide|determine) which\b"
    );
    if sent.ask || sent.has(orders) {
        sent.take(re!(r"(?-u)\bwhich\b"))?;
        let high = sent.takes(re!(
            r"(?-u)\b(?:highest|best|top|first|greatest|largest|most)\b"
        ));
        let low = sent.takes(re!(r"(?-u)\b(?:lowest|worst|bottom|last|least|smallest)\b"));
        let high = match (high.len(), low.len()) {
            (1, 0) => true,
            (0, 1) => false,
            _ => return None,
        };
        let cols: Vec<Named> = sent.columns(table);
        let group = cols.iter().find(|n| wordy(n.col))?.col;
        for named in &cols {
            sent.mark_named(named);
        }
        if cols.iter().any(|n| wordy(n.col) && n.col != group)
            || !sent.clean(&["weighted", "mean", "average", "rounded"], &[])
        {
            return None;
        }
        return set(&mut rules.ask, (group, high));
    }
    let sample = re!(r#"(?-u)\b([a-z]+) \d+\.(\d+)["'`]?$"#);
    if sent.replies() && sent.has(sample) {
        // The sample shows the form: a group's name, then a figure.
        let sample = sent.take(sample)?;
        let word = sent.low(&sample, 1);
        let mut groups = (0..table.head.len())
            .filter(|&c| wordy(c) && table.head.get(c).is_some_and(|h| same_word(h, word)));
        let (group, None) = (groups.next()?, groups.next()) else {
            return None;
        };
        let places = sent.low(&sample, 2).len() as u32;
        sent.take(re!(r"(?-u)\b(?:one|a single|single|1) line\b"));
        sent.bare();
        if !sent.clean(
            &["only", "just", "nothing", "else", "single", "should"],
            &[],
        ) {
            return None;
        }
        return set(&mut rules.form, (group, places));
    }
    let places = re!(
        r"(?-u)\b(?:decimal places?|decimals?|dp|digits after the (?:decimal )?point)\b|\bnearest (?:tenth|hundredth|thousandth)\b"
    );
    if sent.has(places) {
        sent.take(re!(r"(?-u)\bround(?:ed|ing)?\b"));
        let places = match sent.take(re!(
            r"(?-u)\bto (\w+) (?:decimal places?|decimals?|dp|places|digits after the (?:decimal )?point)\b"
        )) {
            Some(hit) => count(sent.low(&hit, 1))?,
            None => {
                let hit =
                    sent.take(re!(r"(?-u)\bto the nearest (tenth|hundredth|thousandth)\b"))?;
                match sent.low(&hit, 1) {
                    "tenth" => 1,
                    "hundredth" => 2,
                    _ => 3,
                }
            }
        };
        // "Round down" and the like would not be ordinary rounding.
        let odd = [
            "up", "down", "half", "even", "odd", "towards", "toward", "away", "truncate",
        ];
        for named in sent.columns(table) {
            sent.mark_named(&named);
        }
        if !(1..=4).contains(&places)
            || !sent.find(&odd).is_empty()
            || !sent.clean(&["mean", "average", "weighted"], &[])
        {
            return None;
        }
        return set(&mut rules.places, places as u32);
    }
    if sent.has(re!(r"(?-u)\bweighted\b")) {
        return defined(sent, table, rules);
    }
    if let Some(hit) = sent.take(re!(
        r"(?-u)\b(?:out of|on a scale (?:of|from) (?:0|1|zero|one) to|from (?:0|1|zero|one) to) (\d+)\b"
    )) {
        let top = whole(sent.low(&hit, 1))?;
        return sent
            .clean(&[], &[])
            .then(|| set(&mut rules.scale, top))
            .flatten();
    }
    rules.filters.push(filter(sent, table)?);
    Some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("eighted") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    // The opening may speak of the job itself in these words.
    let subject = ["average", "mean", "weighted", "best", "top"];
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &table, rules),
        |sent, first| idle(sent, &[], &[&table], first, &subject),
    )?;
    let w = rules.weight?;
    let (by, high) = rules.ask?;
    let (shown, sample) = rules.form?;
    let places = rules.places?;
    // The value is the one other column of figures.
    let [a, b] = figures(&table)[..] else {
        return None;
    };
    let v = if w == a { b } else { a };
    if by != shown || sample != places || w == v || ![a, b].contains(&w) {
        return None;
    }
    let mut names: Vec<&str> = Vec::new();
    let mut sums: Vec<(i128, i128)> = Vec::new();
    for row in &table.rows {
        let mut pass = true;
        for filter in &rules.filters {
            pass &= filter.keeps(row)?;
        }
        // Small bounds keep the cross products below well inside the integer range.
        let (amount, score) = (dec(cell(row, w))?, dec(cell(row, v))?);
        let name = cell(row, by);
        if name.is_empty() || amount > 100_000 * UNIT || score > 100_000 * UNIT {
            return None;
        }
        if rules.scale.is_some_and(|top| score > top * UNIT) {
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
    let mut scored: Vec<(&str, i128, i128)> = Vec::new();
    for (name, (top, bottom)) in names.iter().zip(sums) {
        if bottom == 0 {
            return None;
        }
        scored.push((name, top, bottom));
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
    let shown = round(best.1, best.2, places)?;
    if let Some(next) = next {
        // A runner-up on an exact half could round either way; both must differ.
        let scale = 10i128.checked_pow(places)?;
        let floor = next.1.checked_mul(scale)? / next.2;
        let near = match round(next.1, next.2, places) {
            Some(rounded) => rounded == shown,
            None => floor == shown || floor + 1 == shown,
        };
        if near {
            return None;
        }
    }
    Some(format!("{} {}", best.0, fixed(shown, places)?))
}
