//! Bills from meter readings: stepped unit prices, a reduction for flagged
//! rows and a fixed charge, added up over the table.

use super::exact::{dec, money};
use super::tiers_steps::steps;
use super::{
    flag, head_count, plain_money, prose_of, refs, totalled, Grid, Kind, Page, Prose, UNIT,
};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "each",
    "every",
    "per",
    "then",
    "also",
    "too",
    "both",
    "whole",
    "first",
    "next",
    "more",
    "beyond",
    "past",
    "after",
    "further",
    "extra",
    "additional",
    "another",
    "same",
    "when",
    "if",
    "where",
    "once",
    "total",
    "totals",
    "sum",
    "add",
    "adds",
    "added",
    "adding",
    "plus",
    "top",
    "last",
    "but",
    "while",
    "second",
    "standing",
    "fixed",
    "reading",
    "readings",
    "meter",
    "usage",
    "tariff",
    "service",
    "flat",
    "heat",
    "water",
    "allowed",
];

/// The share of the unit cost a flagged row pays, in hundredths.
fn share(prose: &Prose, flag_head: &str) -> Option<i128> {
    let mut found: Option<i128> = None;
    for s in &prose.sents {
        let named = !s.phrase(flag_head).is_empty();
        let percents = s.open(Kind::Percent);
        let halved = s.has(re!(r"(?-u)\b(?:half|halve|halved|halves)\b"));
        // "The 10% is never taken off the fixed charge": the share said again.
        if let (false, [p], Some(share)) = (named, &percents[..], found) {
            if share == 100 - p.value / UNIT
                && s.has(re!(r"(?-u)\b(?:not|never|\w+n't)\b[a-z ]{0,16}\b(?:off|appl\w+|touch\w*|affect\w*)\b"))
            {
                s.use_num(p);
                continue;
            }
        }
        if !named || percents.is_empty() && !halved {
            continue;
        }
        let off = s.takes(re!(
            r"(?-u)\b(?:off|discount\w*|reduc\w+|deduct\w*|rebate|cut|knocked|taken off|cheaper|less)\b"
        )) > 0;
        let pays = s.has(re!(r"(?-u)(?:%|percent|per cent) of\b"));
        let part = match (&percents[..], halved) {
            // "the 10% doesn't come off that": the share said again.
            ([p], false)
                if found == Some(100 - p.value / UNIT)
                    && s.has(re!(r"(?-u)\b(?:not|never|\w+n't)\b[a-z ]{0,16}\b(?:off|appl\w+|touch\w*|affect\w*)\b")) =>
            {
                s.use_num(p);
                continue;
            }
            ([p], false) if p.value % UNIT == 0 && p.value <= 100 * UNIT => {
                s.use_num(p);
                match (off, pays) {
                    (true, false) => 100 - p.value / UNIT,
                    (false, true) => p.value / UNIT,
                    // "25% off, so 75% of" would be said with two figures.
                    _ => return None,
                }
            }
            ([], true) => {
                s.takes(re!(r"(?-u)\b(?:half|halve|halved|halves)\b"));
                50
            }
            _ => return None,
        };
        if found.is_some() {
            return None;
        }
        found = Some(part);
        s.takes(re!(r"(?-u)\b(?:only|just)\b"));
        s.touch(&["get", "gets", "that"]);
    }
    found
}

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let width = grid.head.len();
    let flags: Vec<usize> = (0..width).filter(|&c| grid.is_flag(c)).collect();
    let figures: Vec<usize> = (0..width)
        .filter(|&c| grid.is_whole(c) && !flags.contains(&c))
        .collect();
    let ([a, b], [marked]) = (&figures[..], &flags[..]) else {
        return None;
    };
    if width != 4 || !grid.is_text(0) || grid.distinct(0).len() != grid.rows.len() {
        return None;
    }
    let prose = prose_of(page)?;
    if !prose.sents.iter().any(|s| !s.open(Kind::Money).is_empty()) {
        return None;
    }
    head_count(&prose, &[grid.rows.len()]);
    if !plain_money(&prose) {
        return None;
    }
    if !totalled(&prose) {
        return None;
    }
    let steps = steps(&prose, None)?;
    // "the price has three levels": so many prices were read.
    for s in &prose.sents {
        for n in s
            .nums
            .iter()
            .filter(|n| matches!(n.kind, Kind::Word | Kind::Plain))
        {
            let count = if n.kind == Kind::Word {
                n.value * UNIT
            } else {
                n.value
            };
            let noun = re!(r"(?-u)^ (?:\w+ )?(?:levels|bands|tiers|steps|rates|brackets|blocks|stages|prices|slabs)\b")
                .is_match(s.after(n.to, 20));
            if noun && s.free(n.from, n.to) && count == steps.rates.len() as i128 * UNIT {
                s.use_num(n);
                s.touch(&[]);
            }
        }
    }
    let part = share(&prose, grid.head.get(*marked)?)?;
    // What is left in money is the fixed charge, said once or more.
    let mut fixed: Option<i128> = None;
    for s in &prose.sents {
        for n in s.open(Kind::Money) {
            if fixed.is_some_and(|f| f != n.value) {
                return None;
            }
            fixed = Some(n.value);
            s.use_num(&n);
            s.touch(&[]);
        }
    }
    // The reduction must plainly leave the fixed charge alone.
    if fixed.is_some() && part != 100 {
        let spared = prose.sents.iter().any(|s| {
            let about = s.has(re!(
                r"(?-u)\$|\b(?:fee|charge|standing|service|fixed|flat|bit|part|discount|reduction|concession|allowance|halve|halved)\b"
            ));
            let kept = s.takes(re!(
                r"(?-u)\b(?:(?:is|are|does|do|did|will|should|can|must)(?: not|n't)|don't|doesn't|isn't|not|never|no)\b(?: \w+){0,6}? (?:discount\w*|reduc\w+|halve\w*|touch\w*|appl\w+|exten\w+|affect\w*|come off|(?:be |is |are |was )?(?:given|allowed|made|taken) (?:on|off|for)|(?:take|takes|knock) (?:\w+ )?off|on|get|gets|subject|for)\b|\bpays? the full\b|\bafter (?:any|the|that) (?:reduction|discount|concession)\b|\bin full\b|\bsame for\b|\bor not\b|\bregardless\b|\bundiscounted\b|\bno discount\b|\bleaves? (?:this|that|it|the \w+(?: \w+)?) alone\b|\bonly (?:on|to|off|for) (?:the |their )?(?:usage|units?|consumption)\b(?: \w+)?"
            )) > 0;
            if about && kept {
                s.touch(&[
                    "discount", "discounted", "reduction", "reduced", "reduce", "halve", "halved",
                    "no", "not", "never",
                ]);
            }
            about && kept
        });
        if !spared {
            return None;
        }
    }
    // Which reading is the later one: said in words, and borne out by the data.
    let value = |row: &Vec<&str>, c: usize| dec(row.get(c).copied()?);
    let forward = |from: usize, to: usize| grid.rows.iter().all(|r| value(r, from) <= value(r, to));
    let (early, late) = match (forward(*a, *b), forward(*b, *a)) {
        (true, false) => (*a, *b),
        (false, true) => (*b, *a),
        _ => return None,
    };
    if !said_forward(&prose, grid, early, late)? {
        return None;
    }
    let values: Vec<&str> = grid.cells(0).collect();
    let turned = |s: &super::Sent| {
        // "10% knocked on", "now plus before".
        let raised = s.has(re!(r"(?-u)%[a-z ]{0,24}\b(?:on|onto|extra|more|higher)\b"))
            && !s.has(re!(
                r"(?-u)\b(?:off|discount\w*|less|reduc\w+|rebate|cheaper|concession)\b"
            ));
        let added = s.has(re!(r"(?-u)\b(?:readings?|read|meter|figure|counter|now|used|units are)\b[ -~]*\b(?:plus|more)\b"))
            && !s.has(re!(r"(?-u)\$|\b(?:minus|less|subtract\w*|take|taking|difference|than)\b"));
        raised || added
    };
    if prose.sents.iter().any(turned) {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\b(?:may|might|can|could|sometimes) (?:get|have|pay|be (?:charged|free|added))\b|\bnext (?:time|year|month|week|order|bill)\b|\$[0-9.]+ (?:for|in) (?:all|the lot|both|the whole)\b|\$[0-9.]+ ?(?:an?|per|each|every|for each|for every|for an?|/) ?(?:\w+ )?(?:week|weeks|fortnight|hour|hours|minute|pair|dozen|hundred|thousand|couple|two|three|four|five|ten|\d+|month|year|day)\b|\b(?:hourly|fortnightly|quarterly|yearly|annual)\b|\b(?:fixed|standing|service|flat|basic) [a-z]+ (?:per|for each|for every) (?:unit|kwh|m3|litre|gb)s?\b|\b(?:minus|less) \$|\$[0-9.]+ in total\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:not|never)(?: be| to be)? (?:reduced|discounted|halved|subject to|touched|taken off|cut|halved|applied to|applies|apply|covered)\b|\b(?:theres )?no (?:discount|reduction|concession|rebate)\b|\b(?:doesn't|does not|don't|do not|doesnt|dont) (?:apply|touch|reduce|extend|cover|get|include|halve|come off|count|take (?:anything|it|this) off)\b|\b(?:discount|reduction|concession|rebate) is not for\b|\band no, |\bor not\b|\bpays? (?:only |just )?half\b|\b(?:is|are|at|gets?) half\b|\bhalf (?:price|off)\b|\bhalved?(?: the| that)?\b|\bhalves\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &values) {
        return None;
    }
    // Amounts are held in ten-thousandths squared times a hundred.
    let mut total = 0i128;
    for row in &grid.rows {
        let used = (value(row, late)? - value(row, early)?) / UNIT;
        let cost = steps.cost(used)?;
        let share = if flag(row.get(*marked)?)? { part } else { 100 };
        let bill = cost
            .checked_mul(share)?
            .checked_add(fixed.unwrap_or(0).checked_mul(100)?)?;
        total = total.checked_add(bill)?;
    }
    money(total, UNIT)
}

/// True unless the wording takes the readings the other way round. Marks
/// the words of the subtraction.
pub(super) fn said_forward(prose: &Prose, grid: &Grid, early: usize, late: usize) -> Option<bool> {
    let (first, second) = (grid.head.get(early)?, grid.head.get(late)?);
    for s in &prose.sents {
        let (Some(e), Some(l)) = (
            s.phrase(first).first().copied(),
            s.phrase(second).first().copied(),
        ) else {
            // The columns under other names: "the reading now less the previous one".
            let minus = re!(
                r"(?-u)\b(?:minus|subtract\w*|take away|less (?:the|their|its|his|her|your|my|our|what|last|previous|prior|opening|earlier|old))\b"
            );
            if let Some(m) = minus.find(&s.low) {
                let newer = re!(
                    r"(?-u)\b(?:now|current|latest|new|newer|closing|later|this|today\w*|end)\b"
                );
                let older = re!(
                    r"(?-u)\b(?:previous|prior|last|old|older|opening|earlier|before|start\w*)\b"
                );
                let (left, right) = (s.text(0, m.start()), s.text(m.start(), s.low.len()));
                if older.is_match(left)
                    && !newer.is_match(left)
                    && newer.is_match(right)
                    && !m.as_str().starts_with("subtract")
                {
                    return Some(false);
                }
                s.takes(minus);
                s.touch(&[
                    "less",
                    "difference",
                    "previous",
                    "prior",
                    "last",
                    "earlier",
                    "latest",
                    "before",
                    "first",
                ]);
            }
            continue;
        };
        let (lo, hi) = (e.1.min(l.1), e.0.max(l.0));
        let between = s.text(lo, hi);
        let minus = re!(r"(?-u)\b(?:minus|less|take away|takes? off)\b| - ").is_match(between);
        let from = re!(r"(?-u)\b(?:away )?from\b").is_match(between)
            && re!(r"(?-u)\b(?:subtract\w*|take|deduct\w*)\b").is_match(s.text(0, lo));
        s.takes(re!(r"(?-u)\b(?:minus|subtract\w*|take away|deduct\w*)\b"));
        s.takes(re!(r"(?-u)\b(?:less|minus|from|and) the (?:opening|closing|first|last|earlier|later|old|new) ones?\b"));
        s.touch(&["less", "difference", "away", "between"]);
        match (minus, from) {
            // "later minus earlier" has the later reading first.
            (true, false) if l.0 > e.0 => return Some(false),
            // "take the earlier from the later" has the earlier first.
            (false, true) if e.0 > l.0 => return Some(false),
            _ => {}
        }
    }
    Some(true)
}
