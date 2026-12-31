//! Stocks of several things in a stated ratio, then amounts used or added,
//! then a second ratio; a quantity at the start or at the end is asked for.
//! The two ratios and the amounts give more equations than unknowns, so
//! which amounts were taken and which were added can be worked out from
//! the numbers: exactly one choice of directions may fit.
use super::page::{self, clean, numbers, strike, Number, Page};
use super::*;

// Words of time and sequence these stories are told with. They are safe
// to leave because a misread story does not fit both ratios.
const TELLING: &[&str] = &[
    "ratio",
    "proportion",
    "each",
    "every",
    "all",
    "total",
    "together",
    "altogether",
    "before",
    "left",
    "both",
    "remaining",
    "once",
    "only",
    "back",
    "combined",
    "other",
    "add",
    "adds",
    "added",
    "adding",
    "rest",
];

/// `r t + sign d = s u` for every item, with positive `t` and `u`.
fn fit(r: &[i128], s: &[i128], d: &[i128], signs: &[i128]) -> Option<(Q, Q)> {
    // Solve the first two items, then check the rest.
    let (r0, r1, s0, s1) = (*r.first()?, *r.get(1)?, *s.first()?, *s.get(1)?);
    let (c0, c1) = (
        signs.first()?.checked_mul(*d.first()?)?,
        signs.get(1)?.checked_mul(*d.get(1)?)?,
    );
    // r0 t - s0 u = -c0 ; r1 t - s1 u = -c1
    let det = r1.checked_mul(s0)?.checked_sub(r0.checked_mul(s1)?)?;
    if det == 0 {
        return None;
    }
    let t = Q::new(c0.checked_mul(s1)?.checked_sub(c1.checked_mul(s0)?)?, det)?;
    let u = Q::new(r1.checked_mul(c0)?.checked_sub(r0.checked_mul(c1)?)?, det)?;
    if !t.positive() || !u.positive() {
        return None;
    }
    for i in 0..r.len() {
        let before = Q::int(*r.get(i)?).mul(t)?;
        let change = Q::int(signs.get(i)?.checked_mul(*d.get(i)?)?);
        if before.add(change)? != Q::int(*s.get(i)?).mul(u)? {
            return None;
        }
    }
    Some((t, u))
}

// Occasions by which one of the two ratios can be told from the other.
const WHEN: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "april",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "spring",
    "summer",
    "autumn",
    "winter",
    "dawn",
    "sunrise",
    "morning",
    "noon",
    "midday",
    "afternoon",
    "dusk",
    "sunset",
    "evening",
    "night",
    "midnight",
    "today",
    "yesterday",
    "tomorrow",
    "last",
    "next",
    "first",
    "once",
    "count",
    "counted",
    "inventory",
    "stocktake",
    "check",
    "opening",
    "opened",
    "open",
    "opens",
    "closing",
    "closed",
    "close",
    "closes",
    "harvest",
];

pub(super) fn solve(page: &Page, lower: &str) -> Option<String> {
    let cued = lower.contains("ratio")
        || lower.contains("proportion")
        || re!(r"\d ?: ?\d").is_match(lower);
    if !cued || matches!(page.form, Form::Json(_)) {
        return None;
    }
    let mut slates = page.slates();
    // The two ratios, in the order told.
    let mut ratios: Vec<(usize, usize, Vec<i128>)> = Vec::new();
    for (s, slate) in slates.iter_mut().enumerate() {
        let found: Vec<(std::ops::Range<usize>, Vec<i128>)> =
            re!(r"\b\d{1,4}(?: ?: ?\d{1,4}){1,4}\b|\b\d{1,4}(?: to \d{1,4}){1,4}\b")
                .find_iter(slate)
                .map(|m| {
                    let parts = re!(r"\d+")
                        .find_iter(m.as_str())
                        .filter_map(|n| n.as_str().parse().ok())
                        .collect();
                    (m.range(), parts)
                })
                .collect();
        for (range, parts) in found {
            ratios.push((s, range.start, parts));
            strike(slate, range);
        }
    }
    // "In proportion to 7, 11 and 4".
    for (s, slate) in slates.iter_mut().enumerate() {
        let listed = re!(
            r"\b(?:proportional to|(?:proportions?|ratio)(?: of| to)?) (\d{1,4}(?:, \d{1,4}){1,3},? and \d{1,4})\b"
        );
        let found: Vec<std::ops::Range<usize>> = listed
            .captures_iter(slate)
            .filter_map(|c| c.get(1).map(|m| m.range()))
            .collect();
        for range in found {
            let parts = re!(r"\d+")
                .find_iter(slate.get(range.clone())?)
                .filter_map(|n| n.as_str().parse().ok())
                .collect();
            ratios.push((s, range.start, parts));
            strike(slate, range);
        }
    }
    ratios.sort_by_key(|(s, at, _)| (*s, *at));
    let [(first_in, _, r), (second_in, _, s)] = ratios.as_slice() else {
        return None;
    };
    let k = r.len();
    if s.len() != k
        || k < 3
        || r.iter().chain(s).any(|n| *n < 1)
        || page.sentences.get(*first_in)?.asks && first_in != second_in
    {
        return None;
    }
    // The amounts that changed: every other number, bar a count of the items.
    let mut amounts: Vec<(usize, Number, String)> = Vec::new();
    let mut counts: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
    for (i, slate) in slates.iter().enumerate() {
        for n in numbers(slate) {
            let plain = !(n.money || n.percent || n.ordinal || n.glued);
            // "the three feeds", "all three", "three kinds of seed".
            let lead = slate.get(..n.at).unwrap_or("");
            let counted = n.value.whole().and_then(|v| usize::try_from(v).ok()) == Some(k)
                && (re!(r"\b(?:the|all|these|those|its|their|of) $").is_match(lead)
                    || matches!(
                        n.unit.as_str(),
                        "kind"
                            | "type"
                            | "sort"
                            | "thing"
                            | "item"
                            | "product"
                            | "material"
                            | "ingredient"
                            | "category"
                            | "pile"
                            | "together"
                            | ""
                    ));
            if counted && plain {
                counts.push((i, n.at..n.end));
                continue;
            }
            if !plain || page.sentences.get(i)?.asks {
                return None;
            }
            let rest = slate.get(n.end..).unwrap_or("").to_string();
            amounts.push((i, n, rest));
        }
    }
    // "The shepherd's three flocks": one number too many, equal to the
    // count of the items and told apart from the changes, is that count.
    if amounts.len() == k + 1 {
        let spare: Vec<usize> = amounts
            .iter()
            .enumerate()
            .filter(|(at, (i, n, _))| {
                i <= first_in
                    && n.value.whole().and_then(|v| usize::try_from(v).ok()) == Some(k)
                    && amounts
                        .iter()
                        .enumerate()
                        .all(|(o, (j, m, _))| o == *at || i != j && n.unit != m.unit)
            })
            .map(|(at, _)| at)
            .collect();
        let [spare] = spare.as_slice() else {
            return None;
        };
        let (i, n, _) = amounts.remove(*spare);
        counts.push((i, n.at..n.end));
    }
    if amounts.len() != k {
        return None;
    }
    // A measure is the word shared after every amount; the item follows it.
    let shared = amounts.iter().all(|(_, n, _)| {
        !n.unit.is_empty() && n.unit == amounts.first().map_or("", |(_, m, _)| m.unit.as_str())
    });
    let measure = if shared {
        amounts.first()?.1.unit.clone()
    } else {
        String::new()
    };
    let mut items: Vec<String> = Vec::new();
    for (_, _, rest) in &amounts {
        let pattern = if shared {
            re!(
                r"^[ -]?[a-z]+ (?:more )?(?:of )?(?:the |their |its |our |my )?(?:more |extra |further |additional )?([a-z]+)"
            )
        } else {
            re!(r"^ (?:more |extra |further |additional )?()?([a-z]+)")
        };
        let c = pattern.captures(rest)?;
        let item = c.get(if shared { 1 } else { 2 })?.as_str();
        // A name that is also a word of change ("rose") must be seen as
        // a member of a list: "red, white and rose".
        let member = crate::harness::pattern::Regex::new(&format!(
            r"(?:, |\band |\bto ){0}\b|\b{0}(?:,| and\b| to\b)",
            regex::escape(item)
        ))
        .ok()?;
        let listed = clean(item, &[])
            || page
                .sentences
                .iter()
                .any(|s| member.is_match(&s.text) && re!(r"\d ?: ?\d|\d to \d").is_match(&s.text));
        if item.len() < 3
            || !listed
            || items.iter().any(|o| same_noun(o, item))
            || matches!(
                item,
                "and" | "are" | "was" | "were" | "has" | "have" | "the" | "from" | "for"
            )
        {
            return None;
        }
        items.push(item.to_string());
    }
    // The order of the items is the order they are listed in beside the
    // first ratio, or in the nearest sentence before it that lists them all.
    let order_in = |text: &str| -> Option<Vec<usize>> {
        let mut seen: Vec<(usize, usize)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let at = re!(r"[a-z]+")
                .find_iter(text)
                .find(|m| m.as_str() == item || same_noun(m.as_str(), item))?
                .start();
            seen.push((at, i));
        }
        seen.sort_unstable();
        Some(seen.into_iter().map(|(_, i)| i).collect())
    };
    let changed_in: Vec<usize> = amounts.iter().map(|(i, _, _)| *i).collect();
    let order = (0..=*first_in)
        .rev()
        .filter(|i| *i == *first_in || !changed_in.contains(i))
        .find_map(|i| order_in(&page.sentences.get(i)?.text))?;
    // Beside the second ratio the items, if listed again, keep that order.
    if second_in != first_in
        && !changed_in.contains(second_in)
        && order_in(&page.sentences.get(*second_in)?.text).is_some_and(|again| again != order)
    {
        return None;
    }
    // Told in one breath with the changes, the items may be listed anew
    // after the last of them: "..., the stocks of tin, zinc and iron are".
    let last = amounts
        .iter()
        .zip(&items)
        .filter(|((i, _, _), _)| i == second_in)
        .max_by_key(|((_, n, _), _)| n.at);
    if let Some(((_, n, rest), item)) = last {
        let from = n.end + rest.find(item.as_str())? + item.len();
        let tail = page.sentences.get(*second_in)?.text.get(from..)?;
        if order_in(tail).is_some_and(|again| again != order) {
            return None;
        }
    }
    // The first ratio told is taken as the older one. "Originally it was"
    // beside the second, or "at the end" beside the first, says otherwise.
    let about = |s: usize| -> Option<&str> {
        let text = page.sentences.get(s)?.text.as_str();
        Some(if first_in == second_in { "" } else { text })
    };
    let older = re!(
        r"\b(?:originally|initially|at first|at the (?:start|beginning|outset)|to (?:begin|start) with|beforehand|had been|used to be)\b"
    );
    let newer = re!(
        r"\b(?:now|then|after|afterwards|left|leaves|leaving|remains?|remaining|finally|final|end|ends|ended|finish|close|closing|becomes?|became|changed)\b"
    );
    let ended = re!(
        r"\b(?:at|in|by) the (?:end|finish|close)\b|\bafterwards\b|^finally\b|^after the [a-z]+,"
    );
    let (one, two) = (about(*first_in)?, about(*second_in)?);
    if older.is_match(two) && !newer.is_match(two) || ended.is_match(one) && !older.is_match(one) {
        return None;
    }
    let mut d = vec![0_i128; k];
    for (place, item) in order.iter().enumerate() {
        let (_, n, _) = amounts.get(*item)?;
        *d.get_mut(place)? = n.value.whole().filter(|v| *v > 0 && *v < 10_000_000)?;
    }
    // Directions: the one choice that fits both ratios.
    let mut fits: Vec<(Vec<i128>, Q, Q)> = Vec::new();
    for mask in 0..(1_u32 << k) {
        let signs: Vec<i128> = (0..k)
            .map(|i| if mask >> i & 1 == 1 { 1 } else { -1 })
            .collect();
        if let Some((t, u)) = fit(r, s, &d, &signs) {
            fits.push((signs, t, u));
        }
    }
    let [(signs, t, u)] = fits.as_slice() else {
        return None;
    };
    // Where the text plainly says which way an amount went, the numbers
    // must agree. A verb after "was" or "were" tells of the amounts before
    // it; any other, of those after it.
    let verb = re!(
        r"\b(?:(sold|sells?|used|uses?|eaten|eats?|ate|consumed?|consumes|removed?|removes|withdrawn|withdraws?|withdrew|went out|gone out|taken out|shipped|issued|dispensed|lost|spent|burned|burnt|drunk|drank|went through|gone through|goes through|gave away|given away)|(delivered|delivery|bought|buys?|added|adds?|received?|receives|arrived?|arrives|brings?|brought|acquired?|acquires|purchased?|purchases|restocked|replenished|gained|taken in(?:to)?|came in|come in))\b"
    );
    for s in 0..page.sentences.len() {
        let text = page.sentences.get(s)?.text.as_str();
        let here: Vec<(usize, usize)> = amounts
            .iter()
            .enumerate()
            .filter(|(_, (i, _, _))| *i == s)
            .map(|(j, (_, n, _))| (n.at, j))
            .collect();
        let verbs: Vec<(usize, i128, bool)> = verb
            .captures_iter(text)
            .filter_map(|c| {
                let m = c.get(0)?;
                // "14 litres have come in" stands after its amount as well.
                let passive = re!(r"^(?:gone|went|came|come) (?:in|out)$").is_match(m.as_str())
                    || re!(r"\b(?:is|are|was|were|been|be|being)(?: [a-z]+)? $")
                        .is_match(text.get(..m.start())?);
                Some((m.start(), if c.get(1).is_some() { -1 } else { 1 }, passive))
            })
            .collect();
        // "8 kg of copper and 4 kg of zinc": told in one breath, both went
        // the same way, whatever the verb.
        for pair in here.windows(2) {
            let [(one_at, one), (two_at, two)] = pair else {
                continue;
            };
            let between = text.get(*one_at..*two_at)?;
            let item = items.get(*one)?;
            let joined = between
                .find(item.as_str())
                .and_then(|at| between.get(at + item.len()..))
                .is_some_and(|tail| {
                    re!(r"^(?: [a-z]+)?(?:,|,? and) $").is_match(tail) && !verb.is_match(tail)
                });
            let sign = |j: &usize| {
                let place = order.iter().position(|i| i == j)?;
                signs.get(place)
            };
            if joined && sign(one)? != sign(two)? {
                return None;
            }
        }
        for (at, j) in &here {
            // Not across the start of another statement ("... and gets").
            let whole = |from: usize, to: usize| {
                text.get(from..to).is_some_and(|between| {
                    !re!(r"(?:[,;]|\band|\bbut|\bthen|\bwhile) [a-z]").is_match(between)
                })
            };
            let after = verbs
                .iter()
                .filter(|(v, _, passive)| v > at && *passive && whole(*at, *v))
                .min_by_key(|(v, _, _)| *v);
            let before = verbs
                .iter()
                .filter(|(v, _, passive)| v < at && !*passive && whole(*v, *at))
                .max_by_key(|(v, _, _)| *v);
            let place = order.iter().position(|i| i == j)?;
            let sign = *signs.get(place)?;
            // The nearer of the two governs.
            let told = match (before, after) {
                (Some(b), Some(a)) => {
                    if at - b.0 <= a.0 - at {
                        Some(b.1)
                    } else {
                        Some(a.1)
                    }
                }
                (Some(b), None) => Some(b.1),
                (None, Some(a)) => Some(a.1),
                (None, None) => None,
            };
            if told.is_some_and(|told| told != sign) {
                return None;
            }
        }
    }
    for (i, n, _) in &amounts {
        let end = if shared { n.unit_end } else { n.end };
        strike(slates.get_mut(*i)?, n.at..end);
    }
    for (i, range) in counts {
        strike(slates.get_mut(i)?, range);
    }
    // The names themselves say nothing more.
    let mut bare = slates.clone();
    for slate in &mut bare {
        let named: Vec<_> = re!(r"[a-z]+")
            .find_iter(slate)
            .filter(|m| items.iter().any(|item| m.as_str() == item))
            .map(|m| m.range())
            .collect();
        for range in named {
            strike(slate, range);
        }
    }
    // The question: the start or the end, the whole or one item.
    let asks: Vec<(usize, &str)> = page
        .sentences
        .iter()
        .zip(&slates)
        .enumerate()
        .filter(|(_, (s, _))| s.asks)
        .map(|(i, (_, slate))| (i, slate.as_str()))
        .collect();
    let [(asked_in, ask)] = asks.as_slice() else {
        return None;
    };
    // A question about what was taken or added is not about a stock: no
    // word of it may come from the telling of the changes alone.
    let mut changes: Vec<&str> = Vec::new();
    for ((i, n, rest), item) in amounts.iter().zip(&items) {
        let text = page.sentences.get(*i)?.text.as_str();
        let lead: Vec<&str> = page::words(text.get(..n.at)?).collect();
        changes.extend(lead.iter().rev().take(2));
        let after = rest
            .find(item.as_str())
            .and_then(|at| rest.get(at + item.len()..))
            .unwrap_or("");
        changes.extend(page::words(after).take(3));
    }
    let elsewhere: Vec<&str> = page
        .sentences
        .iter()
        .enumerate()
        .filter(|(i, s)| !s.asks && !changed_in.contains(i))
        .flat_map(|(_, s)| page::words(&s.text))
        .collect();
    // "Red coins, blue coins and white coins": the word that follows every
    // item names them all.
    let common = |w: &str| {
        amounts.iter().zip(&items).all(|((_, _, rest), item)| {
            rest.find(item.as_str())
                .and_then(|at| rest.get(at + item.len()..))
                .and_then(|after| page::words(after).next())
                .is_some_and(|next| next == w)
        })
    };
    let about_change = page::words(ask)
        .filter(|w| {
            w.len() > 3
                && !matches!(
                    *w,
                    "have"
                        | "been"
                        | "were"
                        | "that"
                        | "this"
                        | "these"
                        | "those"
                        | "with"
                        | "from"
                        | "what"
                )
                && unit(w) != measure
                && !items.iter().any(|item| item == w || same_noun(item, w))
        })
        .any(|w| changes.contains(&w) && !elsewhere.contains(&w) && !common(w));
    let verbs = re!(
        r"\b(?:removed?|added|adds?|sold|sells?|used|uses?|bought|buys?|delivered|eaten|eats?|consumed?|taken|takes?|arrived?|withdrawn|shipped|spent|received?|changed?|lost|gained|differences?|increased?|decreased?|more|less|fewer)\b"
    );
    if about_change || verbs.is_match(ask) {
        return None;
    }
    let at_start = re!(r"\b(?:start|started|beginning|begin|began|first|initially|initial|originally|original|before|opening|outset|earlier)\b").is_match(ask);
    let at_end = re!(r"\b(?:now|end|ended|final|finally|afterwards|after|left|remaining|remain|remains|closing|currently|later)\b").is_match(ask);
    // Words of time the question shares with the ratio it asks about.
    let mut shared_words: Vec<&str> = Vec::new();
    // A word for an occasion that the question shares with only one
    // of the two ratio sentences. Any other shared word ("the
    // shop", "tonnes") does not say which of the two is meant.
    let own = |i: usize, other: usize| {
        let (here, there) = (
            page.sentences.get(i).map_or("", |s| s.text.as_str()),
            page.sentences.get(other).map_or("", |s| s.text.as_str()),
        );
        page::words(ask)
            .filter(|w| WHEN.contains(w))
            .any(|w| page::words(here).any(|h| h == w) && !page::words(there).any(|h| h == w))
    };
    let occasions = (
        first_in != second_in && own(*first_in, *second_in),
        first_in != second_in && own(*second_in, *first_in),
    );
    let start = match (at_start, at_end) {
        // "Later on Monday", when Monday is the day of the first ratio.
        (true, false) if occasions == (false, true) => return None,
        (false, true) if occasions == (true, false) => return None,
        (true, false) => true,
        (false, true) => false,
        (true, true) => return None,
        (false, false) => {
            if first_in == second_in || asked_in == first_in || asked_in == second_in {
                return None;
            }
            let first = match occasions {
                (true, false) => true,
                (false, true) => false,
                _ => return None,
            };
            let told = page
                .sentences
                .get(if first { *first_in } else { *second_in })?;
            shared_words.extend(
                ["last", "next", "first"]
                    .iter()
                    .filter(|w| page::words(&told.text).any(|t| t == **w)),
            );
            first
        }
    };
    let mentioned: Vec<usize> = (0..k)
        .filter(|place| {
            order
                .get(*place)
                .and_then(|i| items.get(*i))
                .is_some_and(|item| page::words(ask).any(|w| w == item || same_noun(w, item)))
        })
        .collect();
    let whole = re!(r"\b(?:total|altogether|together|combined|in all|all|sum|overall|\d)\b")
        .is_match(ask)
        || ask.contains('#');
    // "How many coins were in the chest": no item is singled out, and what
    // is counted is what every item is a kind of, or the measure.
    let everything = mentioned.is_empty()
        && re!(r"\bhow many ([a-z]+)")
            .captures(ask)
            .and_then(|c| c.get(1))
            .is_some_and(|m| {
                !measure.is_empty() && unit(m.as_str()) == measure || common(m.as_str())
            });
    let whole = whole || everything;
    let (scale, shares) = if start { (*t, r) } else { (*u, s) };
    let amount = match mentioned.as_slice() {
        [one] if !whole => Q::int(*shares.get(*one)?).mul(scale)?,
        [one] => {
            // "of flour in total" still names one item.
            let _ = one;
            return None;
        }
        list if (list.is_empty() || list.len() == k) && (whole || list.len() == k) => {
            Q::int(shares.iter().sum()).mul(scale)?
        }
        _ => return None,
    };
    let joining = [
        "total",
        "altogether",
        "together",
        "combined",
        "all",
        "sum",
        "overall",
        "start",
        "first",
        "before",
        "original",
        "originally",
        "initial",
        "initially",
        "end",
        "final",
        "after",
        "left",
        "remaining",
        "later",
        "had",
        "changes",
        "change",
    ];
    if !clean(
        bare.get(*asked_in)?,
        &[&joining[..], &shared_words].concat(),
    ) || re!(r"\b(?:ratio|proportion|percent|fraction|share|each|difference|how many times)\b")
        .is_match(ask)
    {
        return None;
    }
    // An amount asked in another measure is not converted.
    let foreign = re!(
        r"\b(?:kg|kilograms?|kilos?|g|grams?|tonnes?|tons?|lb|pounds?|ounces?|litres?|liters?|gallons?|pints?|ml|millilitres?|bushels?)\b"
    );
    if !measure.is_empty() && foreign.find_iter(ask).any(|m| unit(m.as_str()) != measure) {
        return None;
    }
    if !measure.is_empty() {
        for c in re!(r"\bhow many ([a-z]+)\b|\bin ([a-z]+)(?:$|,)").captures_iter(ask) {
            let named = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            if unit(named) != measure && !matches!(named, "total" | "all" | "the" | "these" | "of")
            {
                return None;
            }
        }
    }
    for (sentence, slate) in page.sentences.iter().zip(&bare) {
        if !sentence.asks && !clean(slate, &[TELLING, page::ORDER].concat()) {
            return None;
        }
    }
    render(amount, &page.form)
}
