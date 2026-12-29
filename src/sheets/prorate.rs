//! Bills for part of a month: a monthly price by plan, charged by the days
//! held, summed per member, with a smallest bill.

use super::exact::{month, show, whole};
use super::{head_count, json_reply, names, prose_of, refs, spots, Kind, Num, Page, Prose, UNIT};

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
    "last",
    "more",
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
    "times",
    "multiply",
    "multiplied",
    "multiplies",
    "multiplying",
    "divide",
    "divided",
    "divides",
    "dividing",
    "but",
    "while",
    "though",
    "per day",
    "pro",
    "count",
    "counts",
    "counted",
    "counting",
    "other",
    "since",
    "because",
    "monthly",
    "rata",
    "prorate",
    "active",
];

/// The monthly price of each plan in the table: each named once beside an
/// amount, all the same way round. A price list may hold plans nobody has.
fn rates<'a>(prose: &Prose, plans: &[&'a str]) -> Option<Vec<(&'a str, i128)>> {
    let mut out: Vec<(&str, i128)> = Vec::new();
    for s in &prose.sents {
        let mut named: Vec<(usize, &str)> = Vec::new();
        for plan in plans {
            let mut at = spots(s, plan);
            // "a nook is $155" for the plan "Nook".
            if at.is_empty() && plan.len() > 2 {
                at = spots(s, &plan.to_ascii_lowercase());
            }
            named.extend(at.into_iter().map(|(from, _)| (from, *plan)));
        }
        let prices: Vec<Num> = s.open(Kind::Money);
        let (Some(first), Some(price)) = (named.iter().map(|n| n.0).min(), prices.first()) else {
            continue;
        };
        let before = first < price.from;
        for (i, price) in prices.iter().enumerate() {
            // The stretch of words that belongs to this price.
            let (from, to) = if before {
                let from = i
                    .checked_sub(1)
                    .and_then(|j| prices.get(j))
                    .map_or(0, |p| p.to);
                (from, price.from)
            } else {
                (price.to, prices.get(i + 1).map_or(s.raw.len(), |p| p.from))
            };
            let mut here = named.iter().filter(|(at, _)| (from..to).contains(at));
            match (here.next(), here.next()) {
                (Some((at, plan)), None) => {
                    if out.iter().any(|(known, _)| known == plan) {
                        return None;
                    }
                    out.push((plan, price.value));
                    s.mark(*at, at + plan.len());
                }
                // Some other plan: a name must stand there.
                (None, _) => {
                    let other = re!(r"(?-u)[ (]([A-Z][a-z]+)[ :=,)]")
                        .captures(s.raw.get(from..to).unwrap_or(""));
                    let word = other.and_then(|c| c.get(1))?;
                    s.mark(from + word.start(), from + word.end());
                }
                _ => return None,
            }
            s.use_num(price);
        }
        s.touch(&[]);
    }
    (out.len() == plans.len()).then_some(out)
}

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let width = grid.head.len();
    let days: Vec<usize> = (0..width).filter(|&c| grid.is_whole(c)).collect();
    let texts: Vec<usize> = (0..width).filter(|c| !days.contains(c)).collect();
    let ([a, b], [t, u]) = (&days[..], &texts[..]) else {
        return None;
    };
    if !grid.is_text(*t) || !grid.is_text(*u) {
        return None;
    }
    let prose = prose_of(page)?;
    let counts = [
        grid.rows.len(),
        grid.distinct(*t).len(),
        grid.distinct(*u).len(),
    ];
    head_count(&prose, &counts);
    if !prose.sents.iter().any(|s| !s.open(Kind::Money).is_empty()) {
        return None;
    }
    if !json_reply(&prose, false) {
        return None;
    }
    // The plan column is the one whose every value has a price.
    let (plan, member, priced) = [(*t, *u), (*u, *t)].into_iter().find_map(|(p, m)| {
        let plans = grid.distinct(p);
        let named = plans.iter().all(|v| {
            prose
                .sents
                .iter()
                .any(|s| names(s, v) || v.len() > 2 && names(s, &v.to_ascii_lowercase()))
        });
        (named && plans.len() <= 8).then_some(())?;
        Some((p, m, rates(&prose, &plans)?))
    })?;
    // The length of the month: one figure, said as often as needed.
    let mut length: Option<i128> = None;
    for s in &prose.sents {
        for n in s.open(Kind::Plain) {
            if (28 * UNIT..=31 * UNIT).contains(&n.value) && n.value % UNIT == 0 {
                if length.is_some_and(|l| l != n.value / UNIT) {
                    return None;
                }
                length = Some(n.value / UNIT);
                s.use_num(&n);
                s.touch(&[]);
            } else if (1900 * UNIT..=2200 * UNIT).contains(&n.value) {
                s.use_num(&n);
            }
        }
    }
    let length = length?;
    // A month named in the wording must be that long.
    for s in &prose.sents {
        for i in 0..s.words.len() {
            if s.word(i) == "may" && s.raw.get(s.words.get(i)?.0..s.words.get(i)?.1) != Some("May")
            {
                continue;
            }
            let Some(m) = month(s.word(i)) else { continue };
            let fits = match m {
                2 => length == 28 || length == 29,
                4 | 6 | 9 | 11 => length == 30,
                _ => length == 31,
            };
            if !fits {
                return None;
            }
        }
    }
    // Both the first and the last day are charged: this has to be said.
    let mut both = false;
    let mut rows_added = false;
    for s in &prose.sents {
        let said = s.takes(re!(
            r"(?-u)\bboth\b|\b(?:count|counts|pays? for|charged? for|include)\b[a-z ]{0,20}\bthe day (?:they|she|he|you|it|someone|somebody) (?:came|come|comes|arrived?|arrives|started?|starts|moved in|joined) and the day (?:they|she|he|you|it) (?:left|leaves?|stopped|ended|moved out|finished)\b|\binclusive(?:ly)?\b|\bas well as\b|\+ ?1\b|\beach count\b|\bneither (?:the |of )?[a-z ]{0,40}\bfree\b|\b(?:the )?first (?:day )?(?:,|and) (?:the )?last days?,? and (?:all|every|any|each|those)[a-z ]* between\b|\bfirst day, (?:the )?last day\b|\bas well as those in between\b|\bincluded\b|\binside\b|\binclud\w+ (?:both )?(?:the |its |their )?(?:first|start\w*|from|arrival|opening|begin\w*)[a-z -]* (?:and|&) (?:the |its |their )?(?:last|end|ending|to|departure|final|closing|leaving)\b"
        )) > 0;
        // "In from day 3 to day 5 pays for 3 days": the counting shown.
        let shown = match s.open(Kind::Plain)[..] {
            [a, b, n] => {
                b.value - a.value + UNIT == n.value
                    && re!(r"(?-u)^ days?\b").is_match(s.after(n.to, 5))
                    && s.has(re!(
                        r"(?-u)\bdays? \d+ (?:to|until|through|-) (?:day )?\d+\b"
                    ))
                    && s.open(Kind::Plain).iter().all(|n| {
                        s.use_num(n);
                        true
                    })
            }
            _ => false,
        };
        if said || shown {
            both = true;
            s.touch(&["not", "just", "between"]);
            if s.any(&["not", "exclusive", "except", "excluding"]) {
                return None;
            }
        }
        // Several rows for one member are added: said in passing, with small counts.
        let several = re!(
            r"(?-u)\b(?:more than one|more than once|twice|(?:on|get|gets|in) (?:a |one )?(?:single |combined |joint )?bill(?: for everything)?|two or more|several|multiple|(?:two|2) (?:rows|lines|stays|entries|periods))\b|\b2\+ "
        );
        if s.has(re!(
            r"(?-u)\badd (?:those|them|these|the two|both)(?: \w+){0,2} (?:up|together)\b"
        )) {
            s.touch(&[]);
        }
        rows_added |= s.has(re!(
            r"(?-u)\badd (?:those|them|these|the two|both)(?: \w+){0,2} (?:up|together)\b"
        ));
        rows_added |= s.has(re!(
            r"(?-u)\bput (?:[a-z]+ )?(?:rows|lines|entries|stays) together\b|\b(?:sum|total\w*|add\w*|together|combined?|all)\b[ -~]{0,60}\b(?:rows|lines|stays|entries|charges|periods|bookings|spells)\b"
        ));
        // "They only pay for part of the month."
        if s.nums.is_empty()
            && s.takes(re!(r"(?-u)\bonly (?:pays?|owes?|(?:is|are|get|gets) (?:billed|charged)) for (?:a )?part of (?:the|a|that) month\b")) > 0
        {
            s.touch(&[]);
        }
        // "Count the days from the first day to the last day."
        if s.has(re!(r"(?-u)\bcount(?:ing)? the days from\b")) {
            s.touch(&["first", "last", "each", "count", "counting"]);
        }
        // "Guests pay for the days they stay."
        if s.has(re!(r"(?-u)\bdays?\b"))
            && s.has(re!(
                r"(?-u)\b(?:pays?|paying|charged?|charges|billed|bills?)\b"
            ))
        {
            s.touch(&[]);
        }
        if s.has(several) {
            s.takes(several);
            if s.has(re!(r"(?-u)\b(?:rows?|lines?|entries|bills?|charges|add|together|table|spells|stays|amounts)\b")) {
                s.vouch();
            }
            rows_added = true;
            s.touch(&["together", "single", "swapped", "two"]);
        }
        if s.has(re!(r"(?-u)\bonly\b[ -~]*\bdays?\b"))
            && s.has(re!(
                r"(?-u)\b(?:pay\w*|paid|charg\w*|bill\w*|owe\w*|cost\w*|rent)\b"
            ))
        {
            s.takes(re!(r"(?-u)\bonly\b"));
            s.touch(&["actually"]);
        }
    }
    if !both {
        return None;
    }
    if !rows_added && grid.distinct(member).len() < grid.rows.len() {
        return None;
    }
    // What is left in money is the smallest bill.
    let mut least: Option<i128> = None;
    for s in &prose.sents {
        let amounts = s.open(Kind::Money);
        if amounts.is_empty() {
            continue;
        }
        let low = s.takes(re!(
            r"(?-u)\b(?:minimum|min|at least|less than|lower than|below|under|floor|raised to|(?:go|goes|move|moves|bumped|taken) up to|smallest|(?:made|brought|topped|rounded|put) up to|(?:not|never|no) less than|not under|not below)\b|\bmax\("
        )) > 0;
        // A cue for a largest bill counts where the amounts stand.
        let near = amounts.first().map_or(0, |n| s.clause(n.from).0);
        let high = re!(
            r"(?-u)\b(?:maximum|cap|capped|at most|more than|above|over|exceeds?|ceiling)\b|\bmin\("
        )
        .is_match(s.text(near, s.low.len()));
        if !low || high {
            return None;
        }
        for n in amounts {
            if least.is_some_and(|l| l != n.value) {
                return None;
            }
            least = Some(n.value);
            s.use_num(&n);
            // "... so if you get less than that, write 25".
            for same in s.open(Kind::Plain) {
                if same.value == n.value
                    && re!(r"(?-u)\b(?:write|put|use|charge|make it|bill|give) $")
                        .is_match(s.before(same.from, 10))
                {
                    s.use_num(&same);
                }
            }
        }
        s.takes(re!(r"(?-u)\b(?:instead|exactly|only|just|flat)\b"));
        s.touch(&[
            "less", "lower", "than", "nobody", "no", "anyone", "any", "comes", "out", "so",
            "there", "that", "subject", "never", "not", "instead",
        ]);
    }
    let mut values: Vec<&str> = grid.distinct(member);
    values.extend(grid.distinct(plan));
    // Plans are named where they are priced; anywhere else they would be a rule.
    let stray = prose.sents.iter().any(|s| {
        // A plan called Pro is not named by "pro rata".
        let rata = re!(r"(?-u)\bpro[- ]rat\w+").find_iter(&s.low).count();
        let pro = re!(r"(?-u)\bpro\b").find_iter(&s.low).count();
        grid.distinct(plan)
            .iter()
            .any(|v| names(s, v) && !(v.eq_ignore_ascii_case("pro") && pro <= rata))
            && s.nums.iter().all(|n| n.kind != Kind::Money)
    });
    if stray {
        return None;
    }
    let members = grid.distinct(member);
    // "Whose total is not under $60": the other side of the rule.
    let other_side = re!(
        r"(?-u)\b(?:if|when|where|should|whose|who|anyone|anybody|any)\b[ -~]*\b(?:not|never|\w+n't)(?: (?:be|come to|comes to|is))? (?:less|lower|smaller|under|below)\b"
    );
    if prose.sents.iter().any(|s| s.has(other_side)) {
        return None;
    }
    let per_day = re!(
        r"(?-u)\bdivided by (?:the )?(?:number of )?days( (?:in|of the month|of that month))?\b"
    );
    let split = |s: &super::Sent| per_day.captures_iter(&s.low).any(|c| c.get(1).is_none());
    let sends = re!(r"(?-u)\b(?:do|will|we) (?:send|issue|raise)\b[ -~]* less than\b");
    if prose.sents.iter().any(|s| split(s) || s.has(sends)) {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\bquarter(?:ly)?\b|\bapart\b|\bseparate bills?\b|\b(?:may|might|can|could|sometimes) (?:get|have|pay|be (?:charged|free|added))\b|\bnext (?:time|year|month|week|order|bill)\b|\bnights?\b|\bdivid\w* by (?:the )?(?:number of )?days (?:in the row|held|used|stayed|occupied|charged|they|he|she|it)\b|\b(?:object|answer|reply) with an? (?:[a-z]+ )?total\b|\$[0-9.]+ ?(?:an?|per|each|every|for each|for every|for an?|/) ?(?:\w+ )?(?:week|weeks|fortnight|hour|hours|minute|pair|dozen|hundred|thousand|couple|two|three|four|five|ten|\d+|day|night|year)\b|\b(?:hourly|fortnightly|quarterly|yearly|annual)\b|\b(?:week|weekly|nightly)\b|\bmultiplied by (?:28|29|30|31)\b|\b(?:some|every)(?:body|one) pays (?:less|under)\b|\bcomes? to more\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:but|and) (?:not|never) less than\b|\bdid not (?:stay|have|hold|keep)\b|\bnobody (?:pays|is billed|owes|is charged)(?: for)? (?:less|under|below)\b|\b(?:not|don't|dont|never) (?:send|issue|raise|make)(?: out)? (?:an? )?(?:bills?|invoices?) (?:of |for )?(?:less|under|below)\b|\bno (?:bill|charge|invoice)s? (?:is|be|are|shall be|should be) (?:of |for )?(?:less|under|below)\b|\b(?:is|be|are) (?:never|not) less than\b|\b(?:in the (?:table|list)|here|there|on it) twice\b|\bfor an? double\b|\blisted twice\b|\bneither the first nor the last day is free\b|\bnever bill under\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &members) {
        return None;
    }
    // Which day column comes first is plain from the data: stays never run backwards.
    let day = |row: &Vec<&str>, c: usize| whole(row.get(c).copied()?);
    let forward = |from: usize, to: usize| grid.rows.iter().all(|r| day(r, from) <= day(r, to));
    let (first, last) = if forward(*a, *b) {
        (*a, *b)
    } else if forward(*b, *a) {
        (*b, *a)
    } else {
        return None;
    };
    let mut sums: Vec<(&str, i128)> = Vec::new();
    for row in &grid.rows {
        let (from, to) = (day(row, first)?, day(row, last)?);
        if from < 1 || to > length {
            return None;
        }
        let key = row.get(plan).copied()?;
        let (_, rate) = priced.iter().find(|(k, _)| *k == key)?;
        let name = row.get(member).copied()?;
        let amount = rate.checked_mul(to - from + 1)?;
        match sums.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = slot.1.checked_add(amount)?,
            None => sums.push((name, amount)),
        }
    }
    let mut out = serde_json::Map::new();
    for (name, sum) in sums {
        // No rounding is stated, so a bill must come to whole cents by itself.
        if sum.checked_mul(100)? % (UNIT * length) != 0 {
            return None;
        }
        let mut bill = sum / length;
        if let Some(least) = least {
            bill = bill.max(least);
        }
        out.insert(name.to_string(), serde_json::from_str(&show(bill)).ok()?);
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
