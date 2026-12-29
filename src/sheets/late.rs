//! Late fees: so much a day, cheaper after the first days, never more than
//! a share of the invoice, added up over the table.

use super::exact::{date, dec, money, month, month_days, whole};
use super::tiers::said_forward;
use super::tiers_steps::steps;
use super::{
    head_count, names, plain_money, prose_of, refs, spots, totalled, Kind, Page, Prose, UNIT,
};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "other",
    "any",
    "penalty",
    "penalties",
    "surcharge",
    "surcharges",
    "between",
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
    "later",
    "before",
    "otherwise",
    "still",
    "yet",
    "until",
    "but",
    "while",
    "count",
    "counts",
    "counted",
    "since",
    "last",
    "second",
    "interest",
    "per day",
    "early",
    "earlier",
    "returned",
    "accrue",
    "allowed",
];

/// Checks what the wording says about month lengths against the calendar,
/// and marks it. `None` when a note is wrong or cannot be read.
fn calendar(prose: &Prose, years: &[i128]) -> Option<()> {
    let names = re!(
        r"(?-u)\b(january|february|march|april|may|june|july|august|september|october|november|december|jan|feb|mar|apr|jun|jul|aug|sept?|oct|nov|dec)\b"
    );
    let full = |short: &str| -> Option<i128> {
        const ALL: [&str; 12] = [
            "january",
            "february",
            "march",
            "april",
            "may",
            "june",
            "july",
            "august",
            "september",
            "october",
            "november",
            "december",
        ];
        month(short).or_else(|| {
            ALL.iter()
                .position(|m| short.len() >= 3 && m.starts_with(short))
                .map(|i| i as i128 + 1)
        })
    };
    for s in &prose.sents {
        let lengths: Vec<_> = s
            .open(Kind::Plain)
            .into_iter()
            .filter(|n| (28 * UNIT..=31 * UNIT).contains(&n.value) && n.value % UNIT == 0)
            .collect();
        let months: Vec<(usize, i128)> = names
            .find_iter(&s.low)
            .filter_map(|m| Some((m.start(), full(m.as_str())?)))
            .collect();
        if lengths.is_empty() || months.is_empty() {
            continue;
        }
        // A year in the note fixes which February is meant.
        let stated: Vec<_> = s
            .open(Kind::Plain)
            .into_iter()
            .filter(|n| (1900 * UNIT..=2200 * UNIT).contains(&n.value))
            .collect();
        let years: Vec<i128> = if stated.is_empty() {
            years.to_vec()
        } else {
            stated.iter().map(|n| n.value / UNIT).collect()
        };
        let mut from = 0;
        for n in &lengths {
            let told: Vec<i128> = months
                .iter()
                .filter(|(at, _)| (from..n.from).contains(at))
                .map(|(_, m)| *m)
                .collect();
            if told.is_empty() {
                return None;
            }
            for m in told {
                if years
                    .iter()
                    .any(|y| month_days(*y, m) != Some(n.value / UNIT))
                {
                    return None;
                }
            }
            from = n.from;
            s.use_num(n);
        }
        if months.iter().any(|(at, _)| *at >= from) {
            return None;
        }
        for n in &stated {
            s.use_num(n);
        }
        s.touch(&["counting"]);
    }
    Some(())
}

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let width = grid.head.len();
    let is_date = |c: &str| date(c).is_some();
    // The due dates are all dates; the paid column may hold one word for "not yet".
    let dated: Vec<usize> = (0..width)
        .filter(|&c| {
            grid.cells(c).any(is_date)
                && grid.distinct(c).iter().filter(|v| !is_date(v)).count() <= 1
        })
        .collect();
    let [x, y] = dated[..] else { return None };
    let marker_of = |c: usize| -> Vec<&str> {
        grid.distinct(c)
            .into_iter()
            .filter(|v| !is_date(v))
            .collect()
    };
    let (due, paid, marker) = match (&marker_of(x)[..], &marker_of(y)[..]) {
        ([], [word]) => (x, y, Some(*word)),
        ([word], []) => (y, x, Some(*word)),
        ([], []) => {
            let named = |c: usize| grid.head.get(c).is_some_and(|h| h.contains("due"));
            match (named(x), named(y)) {
                (true, false) => (x, y, None),
                (false, true) => (y, x, None),
                _ => return None,
            }
        }
        _ => return None,
    };
    let amounts: Vec<usize> = (0..width)
        .filter(|&c| c != x && c != y && grid.is_number(c))
        .collect();
    let amount = match amounts[..] {
        [one] => one,
        // An id column of bare numbers stands first.
        [0, one] => one,
        _ => return None,
    };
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
    let mut years: Vec<i128> = Vec::new();
    for c in [due, paid] {
        for year in grid.cells(c).filter_map(|v| whole(v.get(..4)?)) {
            if !years.contains(&year) {
                years.push(year);
            }
        }
    }
    calendar(&prose, &years)?;
    // The day an open invoice is taken as paid.
    let mut stand_in: Option<i128> = None;
    for s in &prose.sents {
        for n in s.open(Kind::Date) {
            let cued = s.takes(re!(
                r"(?-u)\b(?:treat\w*|count\w*|pretend\w*|take|taken|use|assum\w+|as if|as though|deemed|regard\w*|consider\w*|calculate|reckon\w*|up to|work (?:it )?(?:out|to))\b"
            )) > 0
                || marker.is_some_and(|word| names(s, word));
            if !cued || stand_in.is_some() || marker.is_none() {
                return None;
            }
            stand_in = Some(n.value);
            s.use_num(&n);
            s.touch(&[
                "not", "no", "nothing", "yet", "still", "like", "has", "none",
            ]);
        }
    }
    if marker.is_some() != stand_in.is_some() {
        return None;
    }
    // Examples of the counting: they must fit it, and then say nothing new.
    for s in &prose.sents {
        s.takes(re!(
            r"(?-u)\bonly (?:if|when|once) (?:it |they )?(?:is |was |were |are )?(?:\w+ )?after\b"
        ));
        let counted = re!(
            r"(?-u)\bday after (?:the |its |it's )?(?:due(?: date| day)?|deadline) (?:is|counts as|makes|=) (?:day (?:1|one)|(?:1|one) day)\b"
        );
        if s.takes(counted) > 0 {
            s.touch(&[]);
        }
        let places = s.open(Kind::Ordinal);
        if let ([a, b], [n]) = (&places[..], &s.open(Kind::Plain)[..]) {
            let fits = (b.value - a.value) * UNIT == n.value
                && re!(r"(?-u)^ days?\b").is_match(s.after(n.to, 5));
            if fits && s.has(re!(r"(?-u)\blate\b")) {
                for n in [a, b, n] {
                    s.use_num(n);
                }
                s.touch(&[]);
            }
        }
    }
    let per_day = re!(r"(?-u)\bdays?\b");
    for s in &prose.sents {
        // "They were never returned": why the stand-in date is needed.
        if s.nums.iter().any(|n| n.kind == Kind::Date) {
            s.takes(re!(r"(?-u)\b(?:were|was|have|has|had)(?: been)? never (?:been )?(?:returned|paid|settled|brought back)\b"));
        }
        // How the days are found: "counting from the due date to ...".
        s.takes(re!(r"(?-u)\b(?:by )?counting from\b"));
    }
    let steps = steps(&prose, Some(per_day))?;
    // The most a fee may be: a share of the invoice, or a flat amount.
    let mut share: Option<i128> = None;
    let mut most: Option<i128> = None;
    for s in &prose.sents {
        let percents = s.open(Kind::Percent);
        let flats = s.open(Kind::Money);
        if percents.is_empty() && flats.is_empty() {
            continue;
        }
        let capped = s.takes(re!(
            r"(?-u)\b(?:(?:can|could|may|will|must|shall|should|is|are)(?: not|not|n't)?|can't|never|not|no)(?: \w+){0,2}? (?:more|bigger|greater|higher|larger) than\b|\b(?:can|may|will|must|shall|should)(?: not|not|n't)?(?: never)?(?: \w+)? exceed\b|\b(?:never|not) exceed\w*\b|\b(?:can|will|may|should|must) ?(?:never|not) (?:go|be|come to|rise|run) (?:over|above|beyond)\b|\bnever (?:goes|rises|runs|is) (?:over|above|beyond)\b|\b(?:never|not|cannot|can't|no (?:case|event|circumstances?))\b[a-z ]{0,30}\bexceed\w*\b|\bno (?:charge|fee|fine|penalty|bill|amount|total|late fee) (?:\w+ )?exceeds?\b|\bthe most\b|\bmost (?:they|it|you|we|a|an|any|that|the)\b|\bat most\b|\bup to\b|\b(?:stops?|tops? out) at\b|\bcap(?:s|ped|ping)?\b|\blimit\w*\b|\bmaximum\b|\bmax\b|\bceiling\b|\btrimmed back\b|\breduce\w* (?:it )?to\b|\buse the\b|\bis more than\b|\bcomes to more\b"
        )) > 0;
        let floored = s.has(re!(
            r"(?-u)\b(?:at least|minimum|no less than|not less than)\b"
        ));
        if !capped || floored {
            return None;
        }
        for n in percents {
            if share.is_some_and(|p| p != n.value) || n.value > 100 * UNIT {
                return None;
            }
            share = Some(n.value);
            s.use_num(&n);
        }
        for n in flats {
            if most.is_some_and(|m| m != n.value) {
                return None;
            }
            most = Some(n.value);
            s.use_num(&n);
        }
        s.takes(re!(r"(?-u)\bexcept that\b"));
        s.touch(&[
            "never", "not", "no", "than", "above", "that", "anything", "bigger", "greater",
            "higher", "larger", "however", "though", "instead",
        ]);
    }
    // Paying on time costs nothing: said in many ways, and always meant.
    for s in &prose.sents {
        let on_time = s.has(re!(
            r"(?-u)\b(?:on or before|on time|in time|early|earlier|sooner|by (?:its|the|their) due|no later than|not later than|on the (?:due )?(?:date|day)|(?:zero|0) or|negative)\b|<= ?0\b"
        ));
        let nil = re!(r"(?-u)\b(?:no|not|nothing|nil|zero|free|without|isn't|don't|doesn't)\b");
        if on_time && s.takes(nil) > 0 {
            for n in s.open(Kind::Plain) {
                if n.value == 0 {
                    s.use_num(&n);
                }
            }
            s.takes(re!(r"(?-u)<=|\bor\b"));
            s.vouch();
            s.touch(&["than", "negative", "means", "anything", "fewer", "less"]);
        }
    }
    if !said_forward(&prose, grid, due, paid)? {
        return None;
    }
    let mut values: Vec<&str> = grid.cells(0).collect();
    if let Some(word) = marker {
        // The word for "not yet paid" may be named where its date is given,
        // or where it is explained, with no figure near.
        for s in prose.sents.iter().filter(|s| names(s, word)) {
            if s.nums.iter().any(|n| n.kind == Kind::Date) {
                for (from, to) in spots(s, word) {
                    s.mark(from, to);
                }
                continue;
            }
            let told = re!(r"(?-u)\b(?:means?|says?|said|shows?|showing|marked|recorded|listed|given|paid|settled|returned|invoices?|bills?)\b|[=:]").is_match(&s.low);
            if !s.nums.is_empty() || !told {
                values.push(word);
                break;
            }
            let low = word.to_ascii_lowercase();
            for (from, to) in s.phrase(&low) {
                s.mark(from, to);
            }
            s.touch(&[
                "not", "no", "yet", "still", "nothing", "hasn't", "haven't", "isn't", "never",
            ]);
        }
    }
    // "A bill not paid on time costs nothing" is the rule turned round, and so
    // is "treated as not paid on 2027-03-31".
    let missed = re!(
        r"(?-u)\b(?:not|never|\w+n't)(?: been| yet)* (?:paid|settled|returned|received|brought back|come|came)(?: back)? (?:early|on|by|in|before|within|no later|not later)\b"
    );
    let day = re!(
        r"(?-u)\b(?:not|never|\w+n't)(?: been| yet)* (?:paid|settled|returned|received|brought back|come|came)(?: back)?(?: on)? \d{4}-|\bthe not\b|\bas (?:not|never)\b"
    );
    let twice = re!(
        r"(?-u)\b(?:no|nor|never|not)\b[ -~]*\b(?:not|never) exceed|\b(?:if|when|where|should)\b[ -~]*\b(?:not|never) (?:more|over|above)\b"
    );
    // What says "on time" says that it costs nothing, and "exceed" is a cap.
    let free = re!(r"(?-u)\b(?:no|nothing|free|zero|0|not|never|\w+n't|without)\b");
    let timely = re!(r"(?-u)\b(?:on time|on or before|no later than|early|earlier|exceeds?)\b");
    let turned = |s: &super::Sent| {
        s.has(timely) && !s.has(free)
            || s.has(missed) && s.has(re!(r"(?-u)\b(?:no|nothing|free|zero)\b"))
            || s.has(day)
            || s.has(twice)
    };
    if prose.sents.iter().any(turned) {
        return None;
    }
    // "Its order date": a day the tables do not hold.
    let heads = [due, paid].map(|c| grid.head.get(c).map_or("", |h| h.as_str()));
    let days = "due paid payment paying settlement settled return returned back the this that which its their same no any an a later earlier \
        whose actual end deadline received open";
    let strange = prose.sents.iter().any(|s| {
        re!(r"(?-u)\b([a-z]+) dates?\b")
            .captures_iter(&s.low)
            .filter_map(|c| c.get(1))
            .any(|m| {
                let known = |list: &str| list.split_ascii_whitespace().any(|w| w == m.as_str());
                !known(days) && !heads.iter().any(|h| known(h))
            })
    });
    if strange {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\bhours?\b|\bdays? until\b|\buntil (?:that|the due|its due)\b|\b(?:may|might|can|could|sometimes) (?:get|have|pay|be (?:charged|free|added))\b|\bnext (?:time|year|month|week|order|bill)\b|\d% (?:an?|per|each|every) (?:day|week|month)\b|\b(?:days early|left of (?:the|its))\b|\$[0-9.]+ ?(?:an?|per|each|every|for each|for every|for an?|/) ?(?:\w+ )?(?:week|weeks|fortnight|hour|hours|minute|pair|dozen|hundred|thousand|couple|two|three|four|five|ten|\d+|months?|year)\b|\b(?:hourly|fortnightly|quarterly|yearly|annual)\b|\baverage\b|\bor late\b|\blate or\b|\bunpaid (?:on|by|no later|late|after|date|column)\b|\bas unpaid \d|\bbeen unpaid\b|\bplus (?:the |its |their )?due\b|\bminus \$|\b0 or more\b|^before that\b|\bdays? before (?:the|its|their|that)\b|\bdays before the due\b|\ba day before\b|\bday before\b|\balways\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:no|nothing)(?: (?:late|extra|further))?(?: (?:fees?|charges?|penalty|penalties|interest|surcharge|fines?|is charged|to charge|to pay|due|is due|is owed))\b(?: exceeds?)?|\bno later than\b|\bnot later than\b|\b(?:cannot|can't|cant|can never|can not|never|may not|must not|must never|shall not|will not|will never|won't|does not|doesn't|should not|not)(?: be| go| goes| come| comes| to)?(?: to)? (?:exceed|exceeds|more than|go over|over|above)\b|\bin no case\b|\b(?:is|are) not (?:charged|late)\b|\b(?:not|never|hasn't|haven't|hasnt|havent|has not|have not|isn't|wasn't|weren't)(?: been)?(?: yet)?(?: been)? (?:yet|come back|came back|paid|returned|settled|brought back|received|found|turned up)\b|\b(?:says?|shows?) (?:none|not yet|no)\b|, except that\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &values) {
        return None;
    }
    let mut total = 0i128;
    for row in &grid.rows {
        let settled = row.get(paid).copied()?;
        let when = match (marker, stand_in) {
            (Some(word), Some(day)) if settled == word => day,
            _ => date(settled)?,
        };
        let late = when - date(row.get(due)?)?;
        if late <= 0 {
            continue;
        }
        // Fees are compared with the limit in hundredths of a ten-thousandth squared.
        let mut fee = steps.cost(late)?.checked_mul(100 * UNIT)?;
        if let Some(percent) = share {
            fee = fee.min(percent.checked_mul(dec(row.get(amount)?)?)?);
        }
        if let Some(most) = most {
            fee = fee.min(most.checked_mul(100 * UNIT)?);
        }
        total = total.checked_add(fee)?;
    }
    money(total, UNIT * UNIT)
}
