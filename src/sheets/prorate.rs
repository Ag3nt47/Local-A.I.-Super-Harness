//! Monthly plans charged by days held, summed per member with a minimum bill.

use super::exact::{dec, month, month_days, show, whole, UNIT};
use super::filter::{bounds, compare, Cmp};
use super::lex::{each, idle, totals, Hit, Named, Sent};
use super::text::{cell, same_word, set, table, Doc, Table};

#[derive(Clone, Default)]
struct Rules {
    /// (month, days, year when given)
    month: Option<(i128, i128, Option<i128>)>,
    /// Every month the wording names anywhere.
    months: Vec<i128>,
    divisor: Option<i128>,
    monthly: bool,
    /// Both the first and the last day are charged.
    both: bool,
    summed: bool,
    /// When a total compares like this with the first amount, bill the second.
    least: Option<(Cmp, i128, i128)>,
    /// (plan as written, monthly rate)
    rates: Vec<(String, i128)>,
    /// The column the reply is keyed by.
    form: Option<usize>,
}

/// The two columns of day numbers, and the words that tell them apart.
struct Days {
    cols: [usize; 2],
    words: [Vec<String>; 2],
}

fn days(table: &Table) -> Option<Days> {
    let whole_cols: Vec<usize> = (1..table.head.len())
        .filter(|&c| table.cells(c).all(|v| whole(v).is_some()))
        .collect();
    let [a, b] = whole_cols[..] else { return None };
    let parts = |c: usize| -> Vec<String> {
        table
            .head
            .get(c)
            .map(|h| h.split(' ').map(str::to_string).collect())
            .unwrap_or_default()
    };
    let (one, two) = (parts(a), parts(b));
    let apart = |mine: &[String], other: &[String]| -> Vec<String> {
        mine.iter()
            .filter(|w| !other.contains(w))
            .cloned()
            .collect()
    };
    let words = [apart(&one, &two), apart(&two, &one)];
    (!words[0].is_empty() && !words[1].is_empty()).then_some(Days {
        cols: [a, b],
        words,
    })
}

fn read(sent: &mut Sent, table: &Table, span: &Days, rules: &mut Rules) -> Option<()> {
    if sent.ask {
        return None;
    }
    let cols: Vec<Named> = sent.columns(table);
    for i in 0..sent.len() {
        if let Some(m) = month(sent.word(i)) {
            rules.months.push(m);
            sent.mark_words(i, i + 1);
        }
    }
    let wordy = |c: usize| !table.is_number(c);
    if sent.replies() {
        sent.take(re!(r"(?-u)\bjson (?:object|dictionary|map)\b"))?;
        sent.bare();
        sent.take(re!(r"(?-u)\bin (?:dollars|pounds|euros)\b"));
        sent.take(re!(r"(?-u)\b(?:as|with) (?:a |plain |bare )*numbers?\b"));
        let [named] = cols[..] else { return None };
        sent.mark_named(&named);
        const ALLOW: [&str; 7] = [
            "only", "just", "nothing", "else", "single", "other", "plain",
        ];
        if !wordy(named.col) || !sent.clean(&ALLOW, &[]) {
            return None;
        }
        return set(&mut rules.form, named.col);
    }
    for named in &cols {
        sent.mark_named(named);
    }
    let prices = sent.takes(re!(r"(?-u)\$(\d+(?:\.\d+)?)"));
    if !prices.is_empty() {
        // A price list names a plan before each price; anything else with a
        // price here is the rule for a bill that comes out too small.
        // The plan stands just before each price, or just after each one:
        // "Hot $150, Fixed $240" or "$150 for Hot, $240 for Fixed".
        let is_plan = |i: usize| {
            let key = sent.raw_word(i);
            sent.free(i)
                && (0..table.head.len()).any(|c| wordy(c) && table.cells(c).any(|v| v == key))
        };
        let before = |price: &Hit| {
            let mut at = sent.word_from(price.from);
            while at > 0 && matches!(sent.word(at - 1), "is" | "at" | "costs" | "for") {
                at -= 1;
            }
            at.checked_sub(1).filter(|&i| is_plan(i))
        };
        let after = |price: &Hit| {
            let mut next = sent.word_from(price.to);
            while matches!(sent.word(next), "for" | "a" | "the" | "buys") {
                next += 1;
            }
            Some(next).filter(|&i| is_plan(i))
        };
        let fronts: Vec<usize> = prices.iter().filter_map(before).collect();
        let backs: Vec<usize> = prices.iter().filter_map(after).collect();
        let places = if fronts.len() == prices.len() {
            fronts
        } else {
            backs
        };
        let mut listed = Vec::new();
        for (price, &i) in prices.iter().zip(&places) {
            listed.push((sent.raw_word(i).to_string(), dec(sent.low(price, 1))?));
        }
        for &i in &places {
            sent.mark_words(i, i + 1);
        }
        if listed.len() == prices.len() {
            rules.monthly |= sent.has(re!(r"(?-u)\b(?:monthly|a month|per month|each month)\b"));
            let other = ["daily", "day", "weekly", "week", "nightly", "night"];
            if !rules.rates.is_empty()
                || !sent.find(&other).is_empty()
                || !sent.clean(&["per"], &[])
            {
                return None;
            }
            rules.rates = listed;
            return Some(());
        }
        if !listed.is_empty() {
            return None;
        }
        let mut limits = bounds(&mut Sent::new_like(sent))?;
        limits.retain(|l| !matches!(l.1, Cmp::Eq));
        let figure = |i: usize| prices.get(i).and_then(|p| dec(sent.low(p, 1)));
        let rule = match (&limits[..], prices.len()) {
            // "A minimum of $70" is a floor and "a maximum of $70" a ceiling,
            // whichever way the bound itself reads.
            ([(_, Cmp::Ge, bound)], 2) if sent.has(re!(r"(?-u)\bminimum\b")) => {
                if figure(0) != Some(*bound) || figure(1) != Some(*bound) {
                    return None;
                }
                (Cmp::Lt, *bound, *bound)
            }
            ([(_, Cmp::Le, bound)], 2) if sent.has(re!(r"(?-u)\bmaximum\b")) => {
                if figure(0) != Some(*bound) || figure(1) != Some(*bound) {
                    return None;
                }
                (Cmp::Gt, *bound, *bound)
            }
            ([(_, cmp, bound)], 2) => {
                // The amount billed in its place is the price that is not the bound.
                let other = if figure(0) == Some(*bound) {
                    figure(1)?
                } else {
                    figure(0)?
                };
                (*cmp, *bound, other)
            }
            ([], 1) if sent.has(re!(r"(?-u)\bminimum\b")) => (Cmp::Lt, figure(0)?, figure(0)?),
            // Said twice over with one figure: "nobody pays less than $60: a
            // total under $60 is charged $60".
            (several, n)
                if n >= 2
                    && !several.is_empty()
                    && several.iter().all(|l| {
                        let floor = matches!(l.1, Cmp::Ge) && sent.has(re!(r"(?-u)\bminimum\b"));
                        (matches!(l.1, Cmp::Lt) || floor) && Some(l.2) == figure(0)
                    })
                    && several.iter().any(|l| matches!(l.1, Cmp::Lt))
                    && (1..n).all(|i| figure(i) == figure(0)) =>
            {
                (Cmp::Lt, figure(0)?, figure(0)?)
            }
            _ => return None,
        };
        sent.takes(re!(
            r"(?-u)\b(?:less than|fewer than|under|below|lower than|short of|more than|over|above|at least|at most|minimum|or (?:more|less|lower|higher|above|below))\b"
        ));
        // The rule must speak of a member's whole bill, not of one row.
        let narrow = ["row", "rows", "line", "lines", "stay", "stays", "entry"];
        const ALLOW: [&str; 8] = [
            "if", "instead", "when", "then", "rather", "whenever", "still", "nobody",
        ];
        if !totals(sent) && sent.find(&["bill", "bills", "billed"]).is_empty()
            || !sent.find(&narrow).is_empty()
            || !sent.clean(&ALLOW, &[])
        {
            return None;
        }
        return set(&mut rules.least, rule);
    }
    let mut read_any = false;
    if let Some(hit) = sent.take(re!(
        r"(?-u)\b(?:divided by|divide by|dividing by|over|out of) (\d+)\b|/ ?(\d+)\b"
    )) {
        // The daily share of a monthly rate.
        let by = whole(sent.low(&hit, 1)).or(whole(sent.low(&hit, 2)))?;
        sent.take(re!(r"(?-u)\b(?:times|multiplied by|multiply\w*)\b|\*"))?;
        rules.monthly |= sent.has(re!(r"(?-u)\b(?:monthly|a month|per month|each month)\b"));
        set(&mut rules.divisor, by)?;
        read_any = true;
    }
    if let Some(hit) = sent.take(re!(
        r"(?-u)\b(\d{4} )?(?:has|have|is|lasts|runs for) (\d+) days\b"
    )) {
        // "June has 30 days": the month in hand, which was marked above.
        let m = *rules.months.last()?;
        let year = whole(sent.low(&hit, 1).trim());
        let length = whole(sent.low(&hit, 2))?;
        let real = match year {
            Some(y) => month_days(y, m) == Some(length),
            None => month_days(2001, m) == Some(length) || month_days(2000, m) == Some(length),
        };
        if !real {
            return None;
        }
        set(&mut rules.month, (m, length, year))?;
        // The same sentence may give the sum as well, which goes on below.
        if !read_any {
            return sent.clean(&[], &[]).then_some(());
        }
    }
    // Both ends of a stay are charged: said with a word from each day column.
    let ends: Vec<Vec<usize>> = span
        .words
        .iter()
        .map(|words| {
            (0..sent.len())
                .filter(|&i| words.iter().any(|w| same_word(w, sent.word(i))))
                .collect()
        })
        .collect();
    let named_both = span.cols.iter().all(|c| cols.iter().any(|n| n.col == *c))
        || ends.iter().all(|e| !e.is_empty());
    let both = sent.takes(re!(r"(?-u)\bboth\b|\binclusive\w*\b|\binclud\w+\b"));
    if named_both && !both.is_empty() {
        for i in ends.concat() {
            sent.mark_words(i, i + 1);
        }
        if rules.both {
            return None;
        }
        rules.both = true;
        read_any = true;
    }
    if !read_any {
        // One member on several rows pays for all of them.
        sent.take(re!(
            r"(?-u)\b(?:more than one|several|multiple|two or more|more than once|a number of)\b"
        ))?;
        if !totals(sent) || rules.summed {
            return None;
        }
        rules.summed = true;
    }
    sent.clean(&["where", "when", "if", "whenever"], &[])
        .then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("JSON") || !task.contains('$') || !task.contains(" days") {
        return None;
    }
    let table = table(block)?;
    let span = days(&table)?;
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &table, &span, rules),
        |sent, first| idle(sent, &[], &[&table], first, &[]),
    )?;
    let divisor = rules.divisor?;
    let member = rules.form?;
    // The month length must be a real one, and the divisor must be that length.
    let days = match rules.month {
        Some((m, days, _)) => {
            if rules.months.iter().any(|other| *other != m) {
                return None;
            }
            days
        }
        None if rules.months.is_empty() && (28..=31).contains(&divisor) => divisor,
        None => return None,
    };
    if divisor != days || !rules.both || !rules.monthly || rules.rates.is_empty() {
        return None;
    }
    // The plan column is the one whose every value has a rate.
    let mut plans = (0..table.head.len()).filter(|&c| {
        c != member
            && !table.is_number(c)
            && table
                .cells(c)
                .all(|v| rules.rates.iter().any(|(k, _)| k == v))
    });
    let (plan, None) = (plans.next()?, plans.next()) else {
        return None;
    };
    let keys_distinct = rules
        .rates
        .iter()
        .enumerate()
        .all(|(i, (k, _))| !rules.rates.iter().skip(i + 1).any(|(o, _)| o == k));
    if !keys_distinct || table.is_number(member) {
        return None;
    }
    // Which day column comes first is plain from the data: stays never run backwards.
    let [a, b] = span.cols;
    let forward = |from: usize, to: usize| {
        table
            .rows
            .iter()
            .all(|r| whole(cell(r, from)) <= whole(cell(r, to)))
    };
    let (first, last) = if forward(a, b) {
        (a, b)
    } else if forward(b, a) {
        (b, a)
    } else {
        return None;
    };
    let mut names: Vec<&str> = Vec::new();
    let mut sums: Vec<i128> = Vec::new();
    for row in &table.rows {
        let (from, to) = (whole(cell(row, first))?, whole(cell(row, last))?);
        if from < 1 || to < from || to > days {
            return None;
        }
        let key = cell(row, plan);
        let (_, rate) = rules.rates.iter().find(|(k, _)| k == key)?;
        let name = cell(row, member);
        if name.is_empty() {
            return None;
        }
        let amount = rate.checked_mul(to - from + 1)?;
        match names.iter().position(|n| *n == name) {
            Some(at) => {
                // Several rows for one member need the rule that says to add them.
                if !rules.summed {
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
        if let Some((cmp, bound, other)) = rules.least {
            // Compared exactly, before the division loses anything.
            if compare(sum, cmp, bound.checked_mul(divisor)?) {
                bill = other;
            }
        }
        out.insert((*name).to_string(), serde_json::from_str(&show(bill)).ok()?);
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
