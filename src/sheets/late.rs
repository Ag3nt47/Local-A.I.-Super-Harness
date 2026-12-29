//! Late fees from due and paid dates, with a stepped daily rate and a cap.

use super::exact::{count, date, dec, money, month, month_days, ordinal, whole, UNIT};
use super::lex::{each, idle, money_form, money_reply, totals, Hit, Named, Sent};
use super::text::{cell, set, table, Doc, Table};

#[derive(Clone, Copy)]
enum Cap {
    /// Percent of a column's amount.
    Share(i128, usize),
    Amount(i128),
}

#[derive(Clone, Default)]
struct Rules {
    /// (rate, days at that rate, rate after)
    fee: Option<(i128, i128, i128)>,
    cap: Option<Cap>,
    /// The date that stands in for a missing one.
    unpaid: Option<i128>,
    summed: bool,
    form: bool,
}

/// The two date columns: (due, settled, the word that marks a missing date).
struct Dates {
    due: usize,
    settled: usize,
    marker: Option<String>,
}

fn dates(table: &Table) -> Option<Dates> {
    let mut plain = Vec::new();
    let mut marked = Vec::new();
    for col in 1..table.head.len() {
        let odd: Vec<&str> = table.cells(col).filter(|c| date(c).is_none()).collect();
        if odd.is_empty() {
            plain.push(col);
        } else if odd.len() < table.rows.len() {
            // One word, always the same, may stand where a date is missing.
            let first = odd.first()?;
            let word = !first.is_empty() && first.bytes().all(|b| b.is_ascii_alphabetic());
            if !word || odd.iter().any(|o| o != first) {
                return None;
            }
            marked.push((col, first.to_ascii_lowercase()));
        }
    }
    let due_named = |c: &usize| table.head.get(*c).is_some_and(|h| h.contains("due"));
    match (&plain[..], &marked[..]) {
        ([due], [(settled, marker)]) => Some(Dates {
            due: *due,
            settled: *settled,
            marker: Some(marker.clone()),
        }),
        ([a, b], []) if due_named(a) != due_named(b) => {
            let (due, settled) = if due_named(a) { (*a, *b) } else { (*b, *a) };
            Some(Dates {
                due,
                settled,
                marker: None,
            })
        }
        _ => None,
    }
}

/// Words for settling, grouped by stem.
const GROUPS: [&[&str]; 5] = [
    &["paid", "payment", "pay", "paying", "pays"],
    &["settled", "settlement", "settle", "settling", "settles"],
    &["received", "receipt"],
    &["cleared", "clearance", "clearing"],
    &["returned", "return"],
];

/// What is left of a sentence, where the fee may go by its other names.
fn tidy(sent: &Sent, allow: &[&str]) -> bool {
    let mut all = allow.to_vec();
    all.extend(["penalty", "penalties", "surcharge", "surcharges"]);
    sent.clean(&all, &[])
}

/// Whether the sentence speaks of settling, by the column's name or a usual word.
fn settles(sent: &Sent, cols: &[Named], dates: &Dates) -> bool {
    cols.iter().any(|n| n.col == dates.settled)
        || (0..sent.len()).any(|i| GROUPS.iter().any(|g| g.contains(&sent.word(i))))
}

/// Other words for the date something was settled, by the column's own name.
fn settled_names<'a>(table: &'a Table, dates: &Dates) -> Vec<(usize, &'a str)> {
    let mut out: Vec<(usize, &str)> = table
        .head
        .iter()
        .enumerate()
        .map(|(c, h)| (c, h.as_str()))
        .collect();
    if let Some(head) = table.head.get(dates.settled) {
        for group in GROUPS {
            if head.split(' ').any(|w| group.contains(&w)) {
                out.extend(group.iter().map(|w| (dates.settled, *w)));
            }
        }
    }
    out
}

/// The stepped daily rate, and a cap when the same sentence states one.
fn fee(sent: &mut Sent, table: &Table, cols: &[Named], rules: &mut Rules) -> Option<()> {
    let prices = sent.takes(re!(r"(?-u)\$(\d+(?:\.\d+)?)"));
    let first = sent.take(re!(r"(?-u)\bfirst (\w+)\b"));
    let after = sent.take(re!(
        r"(?-u)\b(?:after|beyond|past|following) (?:the |day )?(\w+)\b|\b(?:thereafter|subsequent\w*)\b"
    ));
    // "From the sixth day on" starts one day later than "after the fifth".
    let (after, shift) = match after {
        Some(hit) => (Some(hit), 0),
        None => (
            sent.take(re!(
                r"(?-u)\bfrom (?:the |day )?(\w+)(?: day)? (?:on|onwards?|forward)\b|\bstarting (?:on|with|from|at) (?:the |day )?(\w+)(?: day)?\b"
            )),
            1,
        ),
    };
    let limit = sent.take(re!(
        r"(?-u)\b(?:never|not|cannot|can't|may not|must not)(?: be)?(?: ever)? (?:more than|exceed|above|over)\b|\b(?:capped at|limited to(?: at most)?|at most|up to a maximum of|a maximum of|maximum of|no more than|a ceiling of|ceiling of|a cap of|cap of|an upper limit of|upper limit of)\b"
    ));
    let share = sent.take(re!(r"(?-u)(\d+(?:\.\d+)?)\s?% of\b"));
    // The sentence falls into parts at its joining words; each part holds one price.
    let mut cuts: Vec<usize> = sent
        .text()
        .bytes()
        .enumerate()
        .filter(|(_, b)| *b == b',')
        .map(|(i, _)| i)
        .collect();
    cuts.extend(
        sent.find(&[
            "plus", "and", "then", "but", "with", "while", "though", "although", "however",
        ])
        .iter()
        .map(|&i| sent.at(i)),
    );
    cuts.sort_unstable();
    let part = |place: usize| cuts.iter().filter(|c| **c <= place).count();
    let price_in = |hit: &Hit| -> Option<i128> {
        let mut inside = prices.iter().filter(|p| part(p.from) == part(hit.from));
        let (one, None) = (inside.next()?, inside.next()) else {
            return None;
        };
        dec(sent.low(one, 1))
    };
    let mut used = 0;
    if let Some(first) = &first {
        let after = after.as_ref()?;
        let days = count(sent.low(first, 1)).filter(|d| (1..=366).contains(d))?;
        // "After the fifth" must name the same day the first rate stops at.
        let named = match sent.low(after, 1) {
            "" if shift == 1 => sent.low(after, 2),
            named => named,
        };
        let same = if shift == 1 {
            let next = days.checked_add(1);
            ordinal(named).is_some_and(|d| Some(d) == next)
                || whole(named).is_some_and(|d| Some(d) == next)
        } else {
            named.is_empty()
                || named == "that"
                || named == "those"
                || ordinal(named) == Some(days)
                || whole(named) == Some(days)
        };
        if !same || part(first.from) == part(after.from) {
            return None;
        }
        set(&mut rules.fee, (price_in(first)?, days, price_in(after)?))?;
        used += 2;
    } else if after.is_some() {
        return None;
    }
    match (&limit, &share) {
        (Some(limit), Some(share)) => {
            let percent = dec(sent.low(share, 1))?;
            let amount: Vec<&Named> = cols
                .iter()
                .filter(|n| table.is_number(n.col) && sent.at(n.first) > share.from)
                .collect();
            let [amount] = amount[..] else { return None };
            if part(limit.from) != part(share.from) || percent > 100 * UNIT {
                return None;
            }
            set(&mut rules.cap, Cap::Share(percent, amount.col))?;
        }
        (Some(limit), None) => {
            set(&mut rules.cap, Cap::Amount(price_in(limit)?))?;
            used += 1;
        }
        (None, Some(_)) => return None,
        (None, None) => {}
    }
    for named in cols {
        sent.mark_named(named);
    }
    const ALLOW: [&str; 5] = ["plus", "but", "though", "although", "however"];
    (used == prices.len() && used > 0 || used == 0 && prices.is_empty() && limit.is_some())
        .then_some(())
        .filter(|_| tidy(sent, &ALLOW))
}

fn calendar(sent: &mut Sent, years: &[i128]) -> Option<()> {
    let mut waiting: Vec<(i128, Option<i128>)> = Vec::new();
    let mut said = 0;
    for i in 0..sent.len() {
        let word = sent.word(i);
        if let Some(m) = month(word) {
            waiting.push((m, None));
        } else if let Some(n) = whole(word) {
            if word.len() == 4 {
                waiting.last_mut()?.1 = Some(n);
            } else {
                // A reminder of a month's length is accepted only when it is true.
                if waiting.is_empty() {
                    return None;
                }
                for (m, year) in waiting.drain(..) {
                    let fits = |y: &i128| month_days(*y, m) == Some(n);
                    let true_for_all = match year {
                        Some(y) => fits(&y),
                        None => !years.is_empty() && years.iter().all(fits),
                    };
                    if !true_for_all {
                        return None;
                    }
                }
                said += 1;
            }
        } else if matches!(
            word,
            "days" | "has" | "have" | "and" | "each" | "both" | "long"
        ) {
        } else {
            continue;
        }
        sent.mark_words(i, i + 1);
    }
    (said > 0 && waiting.is_empty() && tidy(sent, &[])).then_some(())
}

fn read(
    sent: &mut Sent,
    table: &Table,
    found: &Dates,
    years: &[i128],
    rules: &mut Rules,
) -> Option<()> {
    let cols: Vec<Named> = sent.named(&settled_names(table, found));
    if sent.ask {
        if !totals(sent) {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
        }
        rules.summed = true;
        return tidy(sent, &["much"]).then_some(());
    }
    if money_form(sent) {
        money_reply(sent)?;
        rules.summed |= totals(sent);
        return (!std::mem::replace(&mut rules.form, true)).then_some(());
    }
    if let Some(day) = sent.take(re!(r"(?-u)\b\d{4}-\d{2}-\d{2}\b")) {
        // What to use when the settled date is missing.
        let marker = found.marker.as_deref()?;
        let at = (0..sent.len()).find(|&i| sent.free(i) && sent.word(i) == marker)?;
        sent.mark_words(at, at + 1);
        // The date must be given as the day of settling, not of anything else.
        if !settles(sent, &cols, found) {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
        }
        const ALLOW: [&str; 11] = [
            "treated", "treat", "counts", "count", "counted", "if", "still", "same", "should",
            "though", "would",
        ];
        if !tidy(sent, &ALLOW) {
            return None;
        }
        return set(&mut rules.unpaid, date(sent.low(&day, 0))?);
    }
    if sent.has(re!(r"(?-u)[$%]")) {
        return fee(sent, table, &cols, rules);
    }
    if (0..sent.len()).any(|i| month(sent.word(i)).is_some()) {
        return calendar(sent, years);
    }
    let nothing = sent.take(re!(
        r"(?-u)\b(?:no|not any|without(?: a| any)?|free of|zero)(?: late)? (?:fee|fees|charge|charges|penalty|penalties)\b|\bnothing (?:is |to )?(?:charged|added|owed|due|pay)\b|\bis not charged\b"
    ));
    if nothing.is_some() {
        // On time means no fee, which is what a count of days late gives anyway.
        // The fuller wordings first: a bare "on" may sit anywhere.
        let full = sent.take(re!(
            r"(?-u)\b(?:on or before|before or on|on time|in time|early or (?:exactly )?on|no later than|not after)\b"
        ));
        if full.is_none() {
            sent.take(re!(r"(?-u)\b(?:by|on)\b"))?;
        }
        // "Settled late or on the due date" would be some other rule.
        let late = ["late", "after", "overdue", "past", "behind"];
        if cols
            .iter()
            .any(|n| ![0, found.due, found.settled].contains(&n.col))
            || !settles(sent, &cols, found)
            || !sent.find(&late).is_empty()
        {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
        }
        return tidy(
            sent,
            &["when", "if", "whenever", "where", "exactly", "early"],
        )
        .then_some(());
    }
    if sent.has(re!(
        r"(?-u)\bdays? late\b|\blate days?\b|\bdays? overdue\b|\blateness\b"
    )) {
        // How lateness is counted: the settled date less the due date.
        if let Some(minus) = sent.take(re!(r"(?-u)\b(?:minus|less)\b")) {
            let dated = |n: &&Named| n.col != 0;
            let before: Vec<&Named> = cols
                .iter()
                .filter(dated)
                .filter(|n| sent.at(n.first) < minus.from)
                .collect();
            let after: Vec<&Named> = cols
                .iter()
                .filter(dated)
                .filter(|n| sent.at(n.first) > minus.from)
                .collect();
            let (&[first], &[second]) = (&before[..], &after[..]) else {
                return None;
            };
            if first.col != found.settled || second.col != found.due {
                return None;
            }
        } else if let Some(from) = sent.take(re!(r"(?-u)\bfrom\b")) {
            // "From the due date to the day it was settled" runs the same way.
            let later: Vec<&Named> = cols
                .iter()
                .filter(|n| n.col != 0 && sent.at(n.first) > from.from)
                .collect();
            let &[first, second] = &later[..] else {
                return None;
            };
            let joined = (first.end..second.first).any(|i| matches!(sent.word(i), "to" | "until"));
            if first.col != found.due || second.col != found.settled || !joined {
                return None;
            }
        } else if cols
            .iter()
            .any(|n| ![0, found.due, found.settled].contains(&n.col))
        {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
        }
        return tidy(
            sent,
            &[
                "otherwise",
                "other",
                "count",
                "counted",
                "late",
                "lateness",
                "until",
            ],
        )
        .then_some(());
    }
    None
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains('$') || !task.contains(" late") {
        return None;
    }
    let table = table(block)?;
    let found = dates(&table)?;
    let mut years: Vec<i128> = Vec::new();
    for col in [found.due, found.settled] {
        for year in table.cells(col).filter_map(|c| whole(c.get(..4)?)) {
            if !years.contains(&year) {
                years.push(year);
            }
        }
    }
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &table, &found, &years, rules),
        |sent, first| {
            idle(
                sent,
                &[],
                &[&table],
                first,
                &["after", "penalty", "penalties"],
            )
        },
    )?;
    let (rate, days, after) = rules.fee?;
    if !rules.summed || !rules.form {
        return None;
    }
    // Fees are compared with the cap in hundredths of a percent of a ten-thousandth.
    let full = 100 * UNIT;
    let mut total = 0i128;
    for row in &table.rows {
        let settled = cell(row, found.settled);
        let when = match (&found.marker, rules.unpaid) {
            (Some(marker), Some(stand_in)) if settled.eq_ignore_ascii_case(marker) => stand_in,
            _ => date(settled)?,
        };
        let late = when - date(cell(row, found.due))?;
        if late <= 0 {
            continue;
        }
        let fee = rate
            .checked_mul(late.min(days))?
            .checked_add(after.checked_mul((late - days).max(0))?)?;
        let mut fee = fee.checked_mul(full)?;
        match rules.cap {
            Some(Cap::Share(percent, col)) => {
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
