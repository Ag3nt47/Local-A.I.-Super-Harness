//! Metered usage billed in price bands, with a discount flag and a flat charge.

use super::exact::{count, dec, money, whole, UNIT};
use super::lex::{each, idle, money_form, money_reply, totals, Named, Sent};
use super::text::{cell, flag, set, table, Doc, Table};

#[derive(Clone, Default)]
struct Rules {
    /// (later reading, earlier reading); None when only a difference is named
    usage: Option<(usize, usize, bool)>,
    /// (upper edge, rate) for each closed band, in order
    bands: Vec<(i128, i128)>,
    /// Rate for everything past the last edge.
    beyond: Option<i128>,
    /// (flag column, percent off, says it is taken off the usage cost)
    discount: Option<(usize, i128, bool)>,
    /// (amount, says the discount leaves it alone)
    fixed: Option<(i128, bool)>,
    summed: bool,
    form: bool,
}

/// Reads price bands. Each price goes with the description beside it: before
/// it ("the first 10 cost $1.20") or after it ("$1.20 for the first 10").
fn bands(sent: &mut Sent, rules: &mut Rules) -> Option<()> {
    let prices = sent.takes(re!(r"(?-u)\$(\d+(?:\.\d+)?)"));
    let first = prices.first()?;
    let cue = re!(
        r"(?-u)\b(?:first|next|up to|beyond|above|over|past|after|more than|exceeding|rest|remainder|remaining|thereafter|further)\b|\b\d+(?:st|nd|rd|th)? (?:to|through) "
    );
    let before = sent.spots(cue).iter().any(|h| h.to <= first.from);
    let ends = sent.text().len();
    for (k, price) in prices.iter().enumerate() {
        let (from, to) = if before {
            let from = if k == 0 { 0 } else { prices.get(k - 1)?.to };
            (from, price.from)
        } else {
            (price.to, prices.get(k + 1).map_or(ends, |p| p.from))
        };
        let rate = dec(sent.low(price, 1))?;
        let edge = rules.bands.last().map_or(0, |b| b.0);
        if rules.beyond.is_some() {
            return None;
        }
        let inside = |h: &super::lex::Hit| h.from >= from && h.to <= to;
        // Every way the description gives the band's top must agree.
        let mut tops: Vec<Option<i128>> = Vec::new();
        let take = |sent: &mut Sent, pattern: &regex::Regex| -> Vec<Vec<String>> {
            let hits: Vec<super::lex::Hit> =
                sent.spots(pattern).into_iter().filter(inside).collect();
            hits.iter()
                .map(|h| {
                    sent.mark(h.from, h.to);
                    vec![sent.low(h, 1).to_string(), sent.low(h, 2).to_string()]
                })
                .collect()
        };
        for hit in take(
            sent,
            re!(
                r"(?-u)\b(?:beyond|above|over|past|after|more than|exceeding|in excess of)(?: the)?(?: first)? (\d+)\b"
            ),
        ) {
            if whole(hit.first()?)? != edge {
                return None;
            }
            tops.push(None);
        }
        for hit in take(
            sent,
            re!(
                r"(?-u)\b(\d+)(?:st|nd|rd|th)? (?:to|through|up to|until) (?:the )?(\d+)(?:st|nd|rd|th)?\b"
            ),
        ) {
            if whole(hit.first()?)? != edge + 1 {
                return None;
            }
            tops.push(Some(whole(hit.get(1)?)?));
        }
        for hit in take(sent, re!(r"(?-u)\b(?:first|up to|initial) (\d+)\b")) {
            if edge != 0 {
                return None;
            }
            tops.push(Some(whole(hit.first()?)?));
        }
        for hit in take(sent, re!(r"(?-u)\b(?:next|following|further) (\d+)\b")) {
            if edge == 0 {
                return None;
            }
            tops.push(Some(edge + whole(hit.first()?)?));
        }
        for _ in take(
            sent,
            re!(
                r"(?-u)\b(?:the rest|the remainder|remaining|thereafter|beyond that|after that|above that|past that|over that|everything else|any further|all further)\b()"
            ),
        ) {
            if edge == 0 {
                return None;
            }
            tops.push(None);
        }
        let (top, rest) = tops.split_first()?;
        if rest.iter().any(|t| t != top) {
            return None;
        }
        match top {
            Some(top) if *top > edge && *top <= 1_000_000 => rules.bands.push((*top, rate)),
            Some(_) => return None,
            None => rules.beyond = Some(rate),
        }
    }
    // A price for a whole band, rather than for each unit in it, is another scheme.
    let lump = [
        "total",
        "flat",
        "altogether",
        "lot",
        "together",
        "fixed",
        "lump",
    ];
    if !sent.find(&lump).is_empty() || !sent.clean(&["per"], &[]) {
        return None;
    }
    Some(())
}

fn read(sent: &mut Sent, table: &Table, rules: &mut Rules) -> Option<()> {
    let cols: Vec<Named> = sent.columns(table);
    let flags: Vec<&Named> = cols.iter().filter(|n| table.is_flag(n.col)).collect();
    if money_form(sent) && !sent.ask {
        money_reply(sent)?;
        rules.summed |= totals(sent);
        return (!std::mem::replace(&mut rules.form, true)).then_some(());
    }
    if sent.has(re!(r"(?-u)%")) {
        let percent = sent.take(re!(r"(?-u)(\d+(?:\.\d+)?)\s?%"))?;
        let percent = dec(sent.low(&percent, 1))?;
        let [marked] = flags[..] else { return None };
        sent.mark_named(marked);
        let off = sent.takes(re!(
            r"(?-u)\b(?:taken off|knocked off|off|discount\w*|reduction|rebate|deducted from|less)\b"
        ));
        let wide = [
            "whole",
            "entire",
            "total",
            "bill",
            "everything",
            "overall",
            "final",
            "all",
        ];
        let narrow = [
            "usage",
            "consumption",
            "units",
            "unit",
            "metered",
            "volume",
            "variable",
        ];
        let scoped = !sent.find(&narrow).is_empty();
        if off.is_empty()
            || !sent.find(&wide).is_empty()
            || !sent.clean(&["if", "when", "where"], &[])
        {
            return None;
        }
        return set(&mut rules.discount, (marked.col, percent, scoped));
    }
    if sent.has(re!(r"(?-u)\$")) {
        let ranged = sent.has(re!(
            r"(?-u)\b(?:first|next|beyond|above|over|past|more than|up to) \d|\b\d+(?:st|nd|rd|th)? (?:to|through) "
        ));
        if ranged || sent.spots(re!(r"(?-u)\$")).len() > 1 {
            return bands(sent, rules);
        }
        // One price and no range: a charge every bill carries.
        let amount = sent.take(re!(r"(?-u)\$(\d+(?:\.\d+)?)"))?;
        let amount = dec(sent.low(&amount, 1))?;
        if sent.find(&["charge", "fee", "levy"]).is_empty() || !flags.is_empty() || sent.ask {
            return None;
        }
        let spared = sent
            .take(re!(
                r"(?-u)\b(?:never|not|isn't|is not|cannot be|can't be) (?:be )?(?:discounted|reduced)\b|\bdiscount (?:never|does not|doesn't|cannot|can't|will not|won't) (?:apply|applies|be applied|cover|covers|touch|touches|reach|reaches|affect|affects)\b|\bundiscounted\b|\bno discount\b|\bin full\b"
            ))
            .is_some();
        sent.takes(re!(
            r"(?-u)\b(?:then|also|after that|afterwards|finally|in addition|additionally|on top)\b"
        ));
        let odd = ["discount", "discounted", "discounts", "per", "day", "daily"];
        if !sent.find(&odd).is_empty() || !sent.clean(&[], &[]) {
            return None;
        }
        return set(&mut rules.fixed, (amount, spared));
    }
    let minus = sent.takes(re!(
        r"(?-u)\b(?:minus|less|subtract\w*|difference|taken from|take away)\b"
    ));
    if let [minus] = &minus[..] {
        // Which reading is taken from which.
        let numeric: Vec<&Named> = cols
            .iter()
            .filter(|n| table.is_number(n.col) && !table.is_flag(n.col))
            .collect();
        let [one, two] = numeric[..] else { return None };
        let found = match sent.low(minus, 0) {
            "minus" | "less" | "take away" => (one.col, two.col, true),
            "difference" => (one.col, two.col, false),
            _ if sent.has(re!(r"(?-u)\bfrom\b")) => (two.col, one.col, true),
            _ => return None,
        };
        for named in &cols {
            sent.mark_named(named);
        }
        if sent.ask || one.col == two.col || !flags.is_empty() || !sent.clean(&["between"], &[]) {
            return None;
        }
        return set(&mut rules.usage, found);
    }
    if totals(sent) {
        // "Add up the bills of all nine customers": a stated count must be right.
        for i in 0..sent.len() {
            if let Some(n) = count(sent.word(i)).filter(|_| sent.word(i) != "one") {
                if n != table.rows.len() as i128 {
                    return None;
                }
                sent.mark_words(i, i + 1);
            }
        }
        for named in cols.iter().filter(|n| n.col == 0) {
            sent.mark_named(named);
        }
        if !sent.clean(&["much"], &[]) || !flags.is_empty() {
            return None;
        }
        rules.summed = true;
        return Some(());
    }
    None
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains('$') || !task.contains("ecimal") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &table, rules),
        |sent, first| idle(sent, &[], &[&table], first, &[]),
    )?;
    let (now, before, ordered) = rules.usage?;
    if !rules.form || !rules.summed || rules.bands.is_empty() && rules.beyond.is_none() {
        return None;
    }
    // A bare "difference" is read the way that leaves no reading running backwards.
    let (now, before) = if ordered
        || table
            .rows
            .iter()
            .all(|r| dec(cell(r, now)) >= dec(cell(r, before)))
    {
        (now, before)
    } else {
        (before, now)
    };
    let marked = match rules.discount {
        Some((col, percent, scoped)) => {
            // It must be plain that the flat charge is not discounted too.
            let clear = scoped || rules.fixed.is_none_or(|(_, spared)| spared);
            if percent > 100 * UNIT || !clear {
                return None;
            }
            Some((col, percent))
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
        for (edge, rate) in &rules.bands {
            let top = used.min(edge * UNIT);
            if top > floor {
                cost = cost.checked_add((top - floor).checked_mul(*rate)?)?;
            }
            floor = edge * UNIT;
        }
        if used > floor {
            cost = cost.checked_add((used - floor).checked_mul(rules.beyond?)?)?;
        }
        let share = match marked {
            Some((col, percent)) if flag(cell(row, col))? => full - percent,
            _ => full,
        };
        let fixed = rules
            .fixed
            .map_or(0, |f| f.0)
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
