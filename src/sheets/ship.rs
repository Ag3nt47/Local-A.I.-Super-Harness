//! Postage for a table of parcels: a base price by zone that covers some
//! weight, a price for each further kilo, more for express, and nothing
//! at all for dear parcels on the cheap routes.

use super::exact::{dec, money};
use super::ship_rules::{columns, factor, open_to, priced, zones_in};
use super::{
    bound, flag, head_count, plain_money, prose_of, refs, totalled, Cmp, Kind, Page, Sent, UNIT,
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
    "but",
    "while",
    "still",
    "other",
    "either",
    "before",
    "within",
    "because",
    "since",
    "though",
    "whenever",
    "between",
    "next",
    "second",
    "count",
    "counts",
    "counted",
    "counting",
    "separate",
    "fixed",
    "flat",
    "base",
    "starting",
    "overweight",
];

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let cols = columns(grid)?;
    let prose = prose_of(page)?;
    if prose
        .sents
        .iter()
        .map(|s| s.open(Kind::Money).len())
        .sum::<usize>()
        < 3
    {
        return None;
    }
    head_count(&prose, &[grid.rows.len()]);
    if !plain_money(&prose) {
        return None;
    }
    if !totalled(&prose) {
        return None;
    }
    let zones = grid.distinct(cols.zone);
    let flag_head = grid.head.get(cols.express)?;
    let flagged = |s: &Sent| -> Vec<(usize, usize)> {
        let mut out = s.phrase(flag_head);
        // "next day" is also written "next-day": the words are the same.
        if out.is_empty() {
            if let Some(word) = flag_head
                .split(' ')
                .next()
                .filter(|w| w.len() >= 4 && !flag_head.contains(' '))
            {
                out = s.phrase(word);
            }
        }
        out
    };
    // "rules 1 and 2", "(A + B)": pointers to other lines, not figures.
    let pointer = re!(
        r"(?-u)\b(?:rules?|steps?|items?|lines?|points?|parts?|paragraphs?|clauses?) (?:\d|[a-d])\)?(?:(?:,| and| \+| plus| &) (?:\d|[a-d])\)?)*\b|\((?:\d|[a-d]) ?(?:\+|and|plus) ?(?:\d|[a-d])\)|\b\d\) (?:and|\+|plus) \d\)"
    );
    for s in &prose.sents {
        s.takes(pointer);
    }
    let mut pointed: Vec<String> = Vec::new();
    let mut labels: Vec<&str> = Vec::new();
    // The free rule: a value at or above which nothing is charged.
    let mut free: Option<(super::Cmp, i128, Vec<bool>)> = None;
    for (i, s) in prose.sents.iter().enumerate() {
        let nothing = re!(
            r"(?-u)\b(?:free|waived?|waives|no charge|no \w+ (?:shall be|is|will be|are|is to be) (?:payable|charged|due|made|paid)|not charged|nothing|no postage|no shipping|at no cost|zero|without charge)\b"
        );
        // "the postage is $0" says the same with a figure.
        let zero: Vec<_> = s
            .open(Kind::Money)
            .into_iter()
            .filter(|n| n.value == 0)
            .collect();
        if !s.has(nothing) && zero.is_empty() {
            continue;
        }
        for n in s.open(Kind::Money) {
            if n.value == 0 {
                continue;
            }
            let Some(cmp) = bound(s, n.from, n.to) else {
                continue;
            };
            if !cmp.high() || free.is_some() {
                return None;
            }
            // "Express boxes and Remote boxes do not qualify" may stand alone.
            let shut = prose.sents.iter().enumerate().find(|(at, t)| {
                // "This does not apply to ..." is about the sentence before it.
                let next = *at == i + 1 && t.has(re!(r"(?-u)^(?:but |though )?(?:this|that|it) (?:does not|doesn't|never) appl(?:y|ies) to\b"));
                !flagged(t).is_empty()
                    && t.nums.is_empty()
                    && (t.has(re!(r"(?-u)\b(?:not|never|\w+n't) (?:qualif\w+|eligible|included|covered|free|get it)\b|\balways pay\b|\bexcluded\b"))
                        | next)
            }).map(|(_, t)| t);
            let open = match shut.filter(|_| flagged(s).is_empty()) {
                Some(t) => {
                    let named: Vec<usize> = zones_in(t, &zones).iter().map(|z| z.2).collect();
                    let own: Vec<usize> = zones_in(s, &zones).iter().map(|z| z.2).collect();
                    let turned = re!(r"(?-u)\b(?:only|but|unless|except|while|whereas)\b");
                    if t.has(turned) || s.has(turned) || named.is_empty() == own.is_empty() {
                        return None;
                    }
                    for (from, to) in flagged(t)
                        .into_iter()
                        .chain(zones_in(t, &zones).iter().map(|z| (z.0, z.1)))
                    {
                        t.mark(from, to);
                        t.turned_before(from);
                    }
                    t.takes(re!(r"(?-u)\b(?:excluded|free)\b"));
                    if super::deny::turning().find_iter(&t.low).count() > 1 {
                        return None;
                    }
                    t.touch(&[
                        "not", "never", "don't", "doesn't", "aren't", "isn't", "always",
                    ]);
                    (0..zones.len())
                        .map(|z| {
                            if own.is_empty() {
                                !named.contains(&z)
                            } else {
                                own.contains(&z)
                            }
                        })
                        .collect()
                }
                None => open_to(s, &zones, &flagged(s))?,
            };
            // "Rush orders in Rural" is neither all rush orders nor all of Rural.
            for t in std::iter::once(s).chain(shut) {
                let mut named: Vec<(usize, usize, bool)> =
                    flagged(t).into_iter().map(|(a, b)| (a, b, true)).collect();
                named.extend(zones_in(t, &zones).iter().map(|z| (z.0, z.1, false)));
                named.sort_unstable();
                let joined = named.windows(2).all(|pair| match pair {
                    [a, b] if a.2 != b.2 => re!(
                        r"(?-u)\b(?:and|or|nor|if|unless|only|but|except|when|to|is|are)\b|[,;/&]"
                    )
                    .is_match(t.text(a.1, b.0.max(a.1))),
                    _ => true,
                });
                if !joined {
                    return None;
                }
            }
            s.use_num(&n);
            for z in zones_in(s, &zones) {
                s.mark(z.0, z.1);
            }
            // Whatever "unless" brings in must be something this reader knows.
            let last = re!(r"(?-u)\b(?:unless|except|excluding|apart from|other than|barring)\b")
                .find_iter(&s.low)
                .last();
            let known = |at: usize| {
                flagged(s).iter().any(|f| f.0 > at) || zones_in(s, &zones).iter().any(|z| z.0 > at)
            };
            if last.is_some_and(|m| !known(m.start())) {
                return None;
            }
            s.takes(nothing);
            for z in &zero {
                s.use_num(z);
            }
            s.takes(re!(
                r"(?-u)\b(?:only|unless|except|excluding|apart from|other than|barring|but not|(?:with )?(?:two|one) exceptions?|as long as|excludes?|instead)\b"
            ));
            s.touch(&[
                "not", "never", "no", "nor", "neither", "isn't", "aren't", "doesn't", "don't",
                "outside", "provided",
            ]);
            free = Some((cmp, n.value, open));
        }
    }
    let (free_cmp, free_from, open) = free?;
    // The weight the base price covers: one figure, wherever kilos are counted.
    let mut covered: Option<i128> = None;
    let mut up = false;
    for s in &prose.sents {
        for n in s.open(Kind::Plain) {
            let unit = s.text(n.from, n.to).ends_with("kg")
                || re!(r"(?-u)^ ?(?:kg|kgs|kilos?|kilograms?)\b").is_match(s.after(n.to, 11))
                // "kilos over 3"
                || re!(r"(?-u)\b(?:kg|kilos?|kilograms?|weight) (?:over|above|beyond|past) $").is_match(s.before(n.from, 20));
            if !unit {
                continue;
            }
            if covered.is_some_and(|c| c != n.value) {
                return None;
            }
            covered = Some(n.value);
            // "Each kilo not above 5 kg", "not up to 5 kg".
            let front = s.before(n.from, 28);
            if re!(r"(?-u)\b(?:not|never|\w+n't)\b").is_match(front) {
                let plain = re!(r"(?-u)\bnot (?:over|more than|above|exceeding|heavier than) $")
                    .is_match(front);
                let extra = s.has(re!(
                    r"(?-u)\b(?:each|every|per|extra|further|additional|by the)\b"
                ));
                if !plain
                    || extra
                    || !s.has(re!(r"(?-u)\b(?:cover\w*|includ\w*|pays for|carr\w+)\b"))
                {
                    return None;
                }
            }
            // "Up to 5 kg" is what the base covers, "over 5 kg" what it does not.
            match bound(s, n.from, n.to) {
                Some(Cmp::Lt | Cmp::Ge) => return None,
                Some(Cmp::Le) if !s.has(re!(r"(?-u)\b(?:cover\w*|includ\w*|base|basic|flat|standard|start\w*|for|carr\w+)\b|\$")) => {
                    return None;
                }
                _ => {}
            }
            s.use_num(&n);
            up |= s.takes(re!(r"(?-u)\bround(?:s|ed|ing)? (?:[a-z]+ ){0,3}up\b")) > 0;
            s.takes(re!(
                r"(?-u)\b(?:as|so) long as (?:it|they) (?:weighs?|is|are)\b"
            ));
            s.takes(re!(
                r"(?-u)\b(?:up to|in excess of|more than|at most|or less|or under)\b"
            ));
            s.touch(&[]);
        }
    }
    let covered = covered?;
    // Express: the whole charge times a factor.
    let mut times: Option<i128> = None;
    for s in &prose.sents {
        s.takes(re!(r"(?-u)\b(?:the )?weights? (?:is|are) (?:all )?(?:given )?in (?:kg|kgs|kilos?|kilograms?)\b"));
        if flagged(s).is_empty() {
            continue;
        }
        // Told in one breath with the prices, it must come after them and
        // name the whole charge.
        if let Some(price) = s.nums.iter().rfind(|n| n.kind == Kind::Money) {
            let tail = s.text(price.to, s.low.len());
            let named = flagged(s).iter().any(|f| f.0 > price.to);
            let all = re!(
                r"(?-u)\b(?:whole|total|entire|full) (?:charge|cost|price|postage|amount|sum|lot)\b"
            );
            if !named
                || !all.is_match(tail)
                || s.open(Kind::Plain).iter().any(|n| n.from < price.to)
            {
                continue;
            }
        }
        let Some(f) = factor(s) else { continue };
        let sum = re!(
            r"(?-u)\b(?:sum|combined|plus|together|both|whole|total|overall|entire|base-plus-\w+|everything|the lot)\b|\+"
        );
        // The factor is on the whole charge: said so, or said of no part of it.
        let whole = s.has(sum)
            || !s.has(re!(
                r"(?-u)\b(?:base|basic|starting|start|flat|standing|weight|extra|additional|overweight|excess|kg|kilo\w*)\b"
            ));
        s.takes(sum);
        s.takes(re!(r"(?-u)\bmultipl\w+"));
        if times.is_some() || !whole {
            return None;
        }
        times = Some(f);
        // "The sum of rules 1 and 2": those must be the two price rules.
        if let Some(m) = pointer.find(&s.low) {
            pointed.extend(
                re!(r"(?-u)\b(?:\d|[a-d])\b")
                    .find_iter(m.as_str())
                    .map(|m| m.as_str().to_string()),
            );
        }
        for (from, to) in flagged(s) {
            s.mark(from, to);
        }
        s.touch(&["times"]);
    }
    let times = times?;
    // The price lists, in the order told: the base, then the further kilos.
    let mut lists: Vec<Vec<Option<i128>>> = Vec::new();
    let mut current: Vec<Option<i128>> = vec![None; zones.len()];
    for s in &prose.sents {
        if s.open(Kind::Money).is_empty() {
            continue;
        }
        if !["", "-"].contains(&s.label.as_str()) && !labels.contains(&s.label.as_str()) {
            labels.push(&s.label);
        }
        for p in priced(s, &zones)? {
            let all: Vec<usize> = (0..zones.len()).collect();
            let targets = if p.zones.is_empty() { &all } else { &p.zones };
            if targets
                .iter()
                .any(|z| current.get(*z).is_some_and(|c| c.is_some()))
            {
                if current.contains(&None) {
                    return None;
                }
                lists.push(std::mem::replace(&mut current, vec![None; zones.len()]));
            }
            for z in targets {
                *current.get_mut(*z)? = Some(p.amount);
            }
        }
        up |= s.takes(re!(
            r"(?-u)\b(?:part|parts|fraction|fractions|started|begun|bit|portion|partial|rounds? up|rounded up|rounding up|round(?:ed)? (?:\w+ ){1,3}up|into the next|slightly)\b"
        )) > 0;
        // "If there is part of a kilogram left over, round it up."
        if s.takes(re!(r"(?-u)\b(?:if|where|when) (?:there is|there's|you have) (?:a )?(?:part|bit|fraction) of a (?:kg|kilo\w*)(?: left(?: over)?)?,? (?:round|count|charge) (?:it|that) (?:up|as a (?:whole|full) (?:one|kg|kilo\w*))\b")) > 0 {
            s.touch(&[]);
        }
        if s.has(re!(
            r"(?-u)\b(?:round\w* down|complete|completed|full kilo\w* only|pro[- ]?rata)\b"
        )) {
            return None;
        }
        s.touch(&["times"]);
    }
    if current.contains(&None) {
        return None;
    }
    lists.push(current);
    let fits =
        labels.len() == pointed.len() && labels.iter().all(|l| pointed.iter().any(|p| p == l));
    if !labels.is_empty() && !pointed.is_empty() && !fits {
        return None;
    }
    let [base, extra] = &lists[..] else {
        return None;
    };
    for s in &prose.sents {
        up |= s.takes(re!(
            r"(?-u)\b(?:part|fraction|started|begun|partial) (?:of (?:a|one) )?(?:kg|kilo\w*)\b|\b(?:kg|kilo\w*) (?:rounds?|rounded|is rounded|are rounded) up\b|\bround(?:s|ed|ing)? (?:[a-z]+ ){0,4}up(?: to (?:a|one|the next) (?:full|whole) (?:one|kg|kilo\w*))?\b|\b(?:any |a |every )?(?:part|fraction|bit)(?: of (?:a|one) (?:kg|kilo\w*))? (?:counts?|is counted|is charged|charged|treated) as (?:a |one )?(?:full|whole)(?: (?:one|kg|kilo\w*))?\b"
        )) > 0;
    }
    // "The mass column is in kilograms": the unit the rules are told in.
    let other = prose.sents.iter().any(|s| {
        s.has(re!(
            r"(?-u)\b(?:lbs?|pounds?|ounces?|oz|grams?|g|tonnes?|tons?|stone)\b"
        ))
    });
    if !other {
        for s in &prose.sents {
            let unit = re!(
                r"(?-u)\b(?:is|are|given|shown|stated|measured|recorded) in (?:kg|kilos|kilograms)$"
            );
            if s.nums.is_empty() && s.takes(unit) > 0 {
                s.touch(&[]);
            }
        }
    }
    let values: Vec<&str> = grid.cells(0).collect();
    if prose.against(re!(
        r"(?-u)\b(?:may|might|can|could|sometimes) (?:get|have|pay|be (?:charged|free|added))\b|\bnext (?:time|year|month|week|order|bill)\b|\b(?:order|parcel|weight|box|package|item|load|crate) of (?:over|above|more than) \d+ (?:kg|kilo\w*) (?:is|costs?|goes)\b|\b(?:carry|send|take) an? [a-z]+ of (?:over|above|more than)\b|\$[0-9.]+ ?(?:an?|per|each|every|for each|for every|for an?|/) ?(?:\w+ )?(?:week|weeks|fortnight|hour|hours|minute|pair|dozen|hundred|thousand|couple|two|three|four|five|ten|\d+|g|lb|parcel)\b|\b(?:hourly|fortnightly|quarterly|yearly|annual)\b|\b(?:cover\w*|includ\w*|pays for|weight of) (?:an? weight of )?(?:over|above|more than|at least|exactly)\b|\bplus (?:one|an?|two) (?:dollar|bit|little|extra)\b|\b(?:below|under|beneath|before) (?:that|those|this)\b|\bfor no [a-z]+\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:at|makes?|for|there is|there's|is) (?:no|nothing)(?: (?:extra )?(?:charge|cost|fee|carriage|postage))?\b|\bno (?:charge|carriage|cost|fee|postage|shipping)\b|\b(?:doesn't|does not|don't|do not|doesnt|dont) (?:apply to|qualify)\b|\b(?:costs?|pays?) nothing\b|\b(?:and|times) a half\b|\bone and a half\b|\bdouble (?:the|that|this|what|its|their)\b|\btwice (?:the|that|this|what|its|their|as much)\b|\b(?:costs?|pays?|at|is|are|charged|goes? out at|be) (?:charged )?(?:double|twice|doubled|half as much again)\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &values) {
        return None;
    }
    // Free parcels go by the cheap routes: any other reading is a misreading.
    let price = |list: &Vec<Option<i128>>, z: usize| list.get(z).copied().flatten();
    for z in 0..zones.len() {
        if price(base, z)? <= price(extra, z)? {
            return None;
        }
        for y in 0..zones.len() {
            if open.get(z) == Some(&true)
                && open.get(y) == Some(&false)
                && price(base, z)? >= price(base, y)?
            {
                return None;
            }
        }
    }
    let mut total = 0i128;
    for row in &grid.rows {
        let z = zones
            .iter()
            .position(|zone| Some(zone) == row.get(cols.zone))?;
        let express = flag(row.get(cols.express)?)?;
        let (weight, value) = (dec(row.get(cols.weight)?)?, dec(row.get(cols.value)?)?);
        if !express && open.get(z) == Some(&true) && free_cmp.holds(value, free_from) {
            continue;
        }
        let over = (weight - covered).max(0);
        if over % UNIT != 0 && !up {
            return None;
        }
        let kilos = (over + UNIT - 1) / UNIT;
        let charge = price(base, z)?.checked_add(price(extra, z)?.checked_mul(kilos)?)?;
        let charge = charge.checked_mul(if express { times } else { UNIT })?;
        // No rounding is stated, so each charge must be whole cents.
        if charge.checked_mul(100)? % (UNIT * UNIT) != 0 {
            return None;
        }
        total = total.checked_add(charge)?;
    }
    money(total.checked_mul(100)?, UNIT * UNIT)
}
