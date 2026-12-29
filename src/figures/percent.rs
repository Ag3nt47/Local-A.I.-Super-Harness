//! A price built from a cost by percentage steps (a mark-up, cuts, a tax),
//! the last price known, the cost asked for. Each percentage is a step up
//! or a step down, told by the direction word nearest to it; the order of
//! the steps does not change the result, so the steps need not be named.
use super::page::{self, clean, numbers, strike, Page};
use super::*;

const UP: &[&str] = &[
    "above",
    "over",
    "more",
    "higher",
    "greater",
    "up",
    "markup",
    "mark-up",
    "plus",
    "add",
    "adds",
    "added",
    "adding",
    "tax",
    "taxes",
    "vat",
    "gst",
    "surcharge",
    "premium",
    "increase",
    "increased",
    "increases",
    "excess",
    "exceeds",
    "exceed",
    "exceeding",
    "raise",
    "raised",
    "raises",
    "top",
    "onto",
    "+",
    "levy",
    "levied",
    "duty",
    "dearer",
];
const DOWN: &[&str] = &[
    "off",
    "cut",
    "cuts",
    "less",
    "lower",
    "lowers",
    "lowered",
    "below",
    "down",
    "discount",
    "discounts",
    "discounted",
    "reduction",
    "reductions",
    "reduced",
    "reduce",
    "reduces",
    "markdown",
    "decrease",
    "decreased",
    "decreases",
    "drop",
    "drops",
    "dropped",
    "fall",
    "falls",
    "fell",
    "knock",
    "knocks",
    "knocked",
    "deduct",
    "deducted",
    "concession",
    "deduction",
    "minus",
    "rebate",
    "cheaper",
    "slashed",
    "slashes",
    "-",
    "trim",
    "trims",
    "trimmed",
    "shaves",
    "shaved",
    "saving",
    "savings",
    "saves",
    "saved",
    "save",
    "markdowns",
    "allowance",
];
// Words of sequence and of entitlement that say no more than "this step".
const STEPS: &[&str] = &[
    "than",
    "further",
    "another",
    "additional",
    "extra",
    "applied",
    "applies",
    "apply",
    "may",
    "each",
    "every",
    "all",
    "final",
    "total",
    "altogether",
    "after",
    "later",
    "next",
    "first",
    "second",
    "third",
    "last",
    "also",
    "end",
    "sum",
];
// Words that are asking words or too common to place.
const COMMON: &[&str] = &[
    "what",
    "which",
    "how",
    "much",
    "many",
    "is",
    "are",
    "was",
    "were",
    "be",
    "did",
    "does",
    "do",
    "the",
    "a",
    "an",
    "of",
    "in",
    "at",
    "to",
    "for",
    "on",
    "by",
    "with",
    "from",
    "it",
    "its",
    "itself",
    "that",
    "this",
    "have",
    "has",
    "had",
    "and",
    "find",
    "work",
    "out",
    "determine",
    "calculate",
    "compute",
    "give",
    "tell",
    "me",
    "state",
    "amount",
    "exactly",
    "dollar",
    "dollars",
    "originally",
    "price",
    "cost",
    "costs",
    "pay",
    "paid",
    "pays",
    "charge",
    "charged",
    "buy",
    "bought",
    "purchase",
    "purchased",
    "one",
    "need",
    "want",
    "know",
    "please",
    "there",
    "then",
    "so",
    "required",
    "question",
];

/// +1 for a step up, -1 for a step down, by the nearest direction word.
/// In "the reduced price" the word names a price and tells of no step.
fn direction(text: &str, at: usize) -> Option<i128> {
    let mut best: Option<(usize, i128)> = None;
    let mut tied = false;
    let mut here = 0_usize;
    let mut found = Vec::new();
    let mut naming = false;
    let words: Vec<_> = re!(r"[a-z0-9%$#.'+-]+").find_iter(text).collect();
    for (index, m) in words.iter().enumerate().rev() {
        if m.start() <= at {
            here = here.max(index);
        }
        let word = m.as_str().trim_matches(['.', '\'']);
        let participle = word.ends_with("ed") || word.ends_with("-up") || word.ends_with("-down");
        let sign = if naming && participle {
            0
        } else if UP.contains(&word) {
            1
        } else if DOWN.contains(&word) {
            -1
        } else {
            0
        };
        if sign != 0 {
            found.push((index, sign));
        }
        naming = matches!(word, "price" | "prices" | "figure" | "amount" | "rate");
    }
    for (i, sign) in found {
        let far = here.abs_diff(i);
        match best {
            Some((d, s)) if far == d => tied |= s != sign,
            Some((d, _)) if far > d => {}
            _ => {
                best = Some((far, sign));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(_, sign)| sign)
}

/// The one percentage told in a stretch of a sentence.
fn rate_of(page: &Page, s: usize, start: usize, scope: &str) -> Option<Q> {
    let text = page.sentences.get(s)?.text.as_str();
    let mut found = numbers(text)
        .into_iter()
        .filter(|n| n.percent && (start..start + scope.len()).contains(&n.at));
    match (found.next(), found.next()) {
        (Some(n), None) => Some(n.value),
        _ => None,
    }
}

/// Something else is in the sum paid, or the price already holds the tax.
pub(super) fn besides(lower: &str) -> bool {
    re!(
        r"\b(?:deliver(?:y|ed)|shipping|postage|shipped|fees?|tips?|tipped|gratuity|warranty|insurance|gift[- ]wrapp\w+|installation|installed|fitting|deposit|instal?ments?|voucher worth|trade-in)\b",
        r"|\bincluded in (?:the|that|this|its|his|her|their) (?:[a-z'-]+ )?price\b"
    )
    .is_match(lower)
        || {
            // A change that came after the payment is no part of it.
            let after = lower
                .rfind('$')
                .and_then(|at| lower.get(at..))
                .and_then(|rest| rest.split_once(". "))
                .map_or("", |(_, rest)| rest);
            after.split(". ").any(|told| {
                told.contains('%')
                    && re!(r"\b(?:later|afterwards|since|subsequently|then|next|after (?:that|this))\b")
                        .is_match(told)
            })
        }
}

pub(super) fn solve(page: &Page, lower: &str) -> Option<String> {
    if !lower.contains('%') && !lower.contains("percent") && !lower.contains("per cent") {
        return None;
    }
    if !re!(r"\b(?:pay|paid|pays|cost|costs|charge|charged|bought|buy|purchase)\b").is_match(lower)
    {
        return None;
    }
    if matches!(page.form, Form::Json(_)) {
        return None;
    }
    if besides(lower) {
        return None;
    }
    let mut slates = page.slates();
    for slate in &mut slates {
        page::strike_all(slate, re!(r"\ba pair of\b"));
    }
    let mut factor = Q::int(1);
    let mut steps = 0;
    let mut paid: Option<(usize, usize, Q, String)> = None;
    // Where the second step begins: what stands before it tells of the cost.
    let mut second: Option<(usize, usize)> = None;
    // Each step: its sentence, where its clause starts, the clause, its sign.
    let mut told: Vec<(usize, usize, &str, i128)> = Vec::new();
    for (s, sentence) in page.sentences.iter().enumerate() {
        let text = sentence.text.as_str();
        let all = numbers(text);
        let rates = all.iter().filter(|n| n.percent).count();
        for n in &all {
            if n.glued || n.ordinal || sentence.asks {
                return None;
            }
            if n.percent {
                // "reduced to 75%" is not a step of 75%.
                let before = text.get(..n.at).unwrap_or("").trim_end();
                let after = text.get(n.end..).unwrap_or("").trim_start();
                let aimed = re!(r"\bto(?: (?:a|an|the|just|only))?$").is_match(before)
                    && !re!(r"^(?:off|discount|more|less|tax|reduction)\b").is_match(after);
                // "By more than 25%", "up to by 25%": a bound, not a rate.
                let bound = re!(
                    r"\b(?:more|less|fewer|greater|higher|lower) than(?: by)?$|\bat (?:least|most)(?: by)?$|\b(?:up to|as much as|over|under|above|below)(?: by)?$"
                )
                .is_match(before);
                if aimed || bound || n.money {
                    return None;
                }
                let (start, clause) = page::clauses(text)
                    .into_iter()
                    .find(|(start, c)| *start <= n.at && n.at < start + c.len())?;
                let sign = match direction(clause, n.at - start) {
                    Some(sign) => sign,
                    None if rates == 1 => direction(text, n.at)?,
                    None => return None,
                };
                // A tax removed or a surcharge that cuts: the nearest word
                // would hide what the clause says, or it makes no sense.
                let levy = re!(r"\b(?:tax|vat|gst|surcharge|levy|duty|mark-?up)\b");
                let undone = re!(r"\b(?:remov|refund|waiv|reclaim|subtract|deduct)[a-z]*\b");
                let step_text = if rates == 1 { text } else { clause };
                if levy.is_match(clause) && undone.is_match(clause)
                    || sign < 0 && re!(r"\b(?:surcharge|levy)\b").is_match(step_text)
                {
                    return None;
                }
                let rate = n.value.div(Q::int(100))?;
                let step = if sign > 0 {
                    Q::int(1).add(rate)?
                } else {
                    Q::int(1).sub(rate)?
                };
                if !step.positive() || n.value.n > n.value.d.checked_mul(900)? {
                    return None;
                }
                factor = factor.mul(step)?;
                steps += 1;
                if steps == 2 {
                    second = Some((s, start));
                }
                let scope = if rates == 1 {
                    (0, text)
                } else {
                    (start, clause)
                };
                // "Friday: 20% off" is told from its label on.
                let labelled = text.get(..scope.0).is_some_and(|lead| {
                    lead.trim_end().ends_with(':')
                        && !lead.contains([',', ';'])
                        && lead.matches(':').count() == 1
                });
                let from = if labelled { 0 } else { scope.0 };
                told.push((s, from, text.get(from..scope.0 + scope.1.len())?, sign));
                strike(slates.get_mut(s)?, n.at..n.end);
            } else if n.money || matches!(n.unit.as_str(), "$") {
                let lead = text.get(..n.at).unwrap_or("").trim_end();
                let hedged = re!(r"\b(?:over|under|about|around|nearly|almost|roughly|approximately|least|most|up to|than|just|only|some)$")
                    .is_match(lead)
                    && !re!(r"\b(?:hand|hands|handed|handing|fork|forks|forked|forking) over$").is_match(lead);
                if hedged || paid.replace((s, n.at, n.value, n.unit.clone())).is_some() {
                    return None;
                }
                let end = if n.money { n.end } else { n.unit_end };
                strike(slates.get_mut(s)?, n.at..end);
            } else {
                return None;
            }
        }
    }
    let (paid_in, paid_at, paid, _) = paid?;
    if !(1..=8).contains(&steps) || !paid.positive() {
        return None;
    }
    let second = second.unwrap_or((paid_in, paid_at));
    // "The cost is 20% below the shelf price" works the cost out from the
    // price, which is not a step from the cost to a price.
    let payer = page
        .sentences
        .iter()
        .filter(|s| s.asks)
        .find_map(|s| {
            re!(r"\b(?:did|does|do|had|has) (?:[a-z']+ ){0,4}?([a-z']+) (?:itself |himself |herself |originally |first )?(?:pay|paid|give|given|buy|bought|spend|spent)\b")
                .captures(&s.text)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str())
        })
        .unwrap_or("");
    // One step must rise from the cost itself: the first, or one that
    // names the cost when the steps are told backwards.
    let costs = re!(
        r"\b(?:costs?|costing|wholesale|purchase[ds]?|pay|pays|paid|paying|buy|buys|bought|buying|gave|given|spent|spends|charge[ds]?|outlay|acquired|supplier|invoice)\b|\bmark(?:s|ed|ing)?\b.{0,30}\bup\b|\bmark-?up\b"
    );
    let plainly = re!(
        r"\b(?:costs?|costing|wholesale|outlay)\b|\bmark(?:s|ed|ing)?\b.{0,30}\bup\b|\bmark-?up\b"
    );
    let levy = re!(r"\b(?:tax|taxes|vat|gst|levy|duty|surcharge)\b");
    let from_cost = told.iter().enumerate().any(|(i, (s, _, scope, sign))| {
        let here = page
            .sentences
            .get(*s)
            .is_some_and(|x| costs.is_match(&x.text));
        let before = s
            .checked_sub(1)
            .and_then(|p| page.sentences.get(p))
            .is_some_and(|x| costs.is_match(&x.text));
        let named = plainly.is_match(scope)
            || costs.is_match(scope) && page::words(scope).any(|w| w == payer);
        *sign > 0 && !levy.is_match(scope) && (named || i == 0 && (here || before))
    });
    if !from_cost {
        return None;
    }
    // A tax or a discount told without its rate leaves the cost open.
    let taxed = page.sentences.iter().any(|s| {
        !s.asks
            && re!(r"\b(?:tax|vat|gst)\b").is_match(&s.text)
            && !re!(r"\b(?:before|without|no|excluding|free of) (?:any |the |sales )?(?:tax|vat|gst)\b|\btax[- ]free\b")
                .is_match(&s.text)
    });
    let rises = told.iter().filter(|(_, _, _, sign)| *sign > 0).count();
    if taxed && rises < 2 {
        return None;
    }
    let bare_cut = page.sentences.iter().any(|s| {
        let parts = page::clauses(&s.text);
        parts.iter().enumerate().any(|(i, (_, c))| {
            re!(r"\b(?:gets?|got|receives?|received|given|offered|takes?|allowed|enjoys?) (?:a|an|another)(?: [a-z]+){0,2} (?:discount|reduction|rebate|concession)\b")
                .is_match(c)
                && !c.contains('%')
                && !parts.get(i + 1).is_some_and(|(_, next)| next.contains('%') && !levy.is_match(next))
        })
    });
    if bare_cut {
        return None;
    }
    for (_, _, scope, sign) in &told {
        let costed = re!(r"\b(?:costs?|costing|wholesale|purchase|buying price|invoice|supplier|trade price|maker|manufacturer|wholesaler|publisher|grower|factory|importer|distributor)\b").is_match(scope);
        let bought = re!(r"\b(?:pay|pays|paid|paying|buy|buys|bought|buying|gave|spent)\b")
            .is_match(scope)
            && page::words(scope).any(|w| w == payer);
        let derived = re!(r"\b(?:costs?|wholesale(?: price)?|purchase price|(?:cost|buying|trade|invoice) price) (?:is|was|=|equals|being|works out at|comes to)\b").is_match(scope);
        if *sign < 0 && (costed || bought) || derived {
            return None;
        }
    }
    // A step works on the price the step before it left. A price it names
    // ("off the sale price") must have got its name no earlier than that
    // step; a name from further back is another price.
    let first_seen = |name: &str, at: (usize, usize)| {
        let literal = page.sentences.iter().enumerate().find_map(|(s, sentence)| {
            let found = sentence.text.match_indices(name).find(|(at, _)| {
                sentence
                    .text
                    .get(at + name.len()..)
                    .is_some_and(|t| t.starts_with(" price"))
            });
            found.map(|(at, _)| (s, at))
        });
        if literal.is_some_and(|seen| seen < at) {
            return literal;
        }
        page.sentences.iter().enumerate().find_map(|(s, sentence)| {
            re!(r"[a-z]+")
                .find_iter(&sentence.text)
                .find(|m| {
                    let w = m.as_str();
                    let stem = w.len() >= 4 && name.len() >= 4 && w.get(..4) == name.get(..4);
                    w == name || stem || same_noun(w, name)
                })
                .map(|m| (s, m.start()))
        })
    };
    for (i, (s, start, scope, _)) in told.iter().enumerate().skip(1) {
        let (before_s, before_start, _, before_sign) = told.get(i - 1)?;
        for c in re!(r"\b([a-z]+(?:-[a-z]+)*)(?:'s?)? price\b").captures_iter(scope) {
            let Some(whole) = c.get(1) else {
                continue;
            };
            // "End-of-season price": the last full word names it.
            let name = whole
                .as_str()
                .rsplit('-')
                .find(|part| part.len() >= 4)
                .unwrap_or(whole.as_str());
            let at = (*s, start + whole.start());
            let seen = first_seen(name, at).filter(|seen| *seen < at);
            match (name, seen) {
                (
                    "the" | "that" | "this" | "its" | "new" | "resulting" | "current" | "latest"
                    | "a" | "which" | "whose",
                    _,
                ) => {}
                ("sale" | "discounted" | "reduced" | "lower" | "lowered" | "discount", _)
                    if *before_sign < 0 => {}
                // The price paid for the thing is never the one a later step works on.
                (
                    "cost" | "purchase" | "wholesale" | "buying" | "supplier" | "original"
                    | "initial" | "starting" | "base",
                    _,
                ) => return None,
                (_, Some(seen)) if seen < (*before_s, *before_start) => return None,
                (_, Some(_)) => {}
                // A name not met before: after the second step, the usual
                // names of the first price point back too far.
                (
                    "list" | "listed" | "marked" | "shelf" | "sticker" | "tag" | "retail"
                    | "regular" | "normal" | "full" | "standard" | "usual" | "ticket" | "catalogue"
                    | "catalog" | "advertised" | "asking" | "label",
                    None,
                ) if i >= 2 => return None,
                (_, None) => {}
            }
        }
    }
    // "A visitor pays ...": after cuts for a member or a friend, a payer
    // who is just anyone, first met here, may not be the one they are for.
    if let Some(sentence) = page.sentences.get(paid_in) {
        let anyone = re!(
            r"\b(?:visitor|customer|shopper|buyer|passer-by|stranger|tourist|guest|public|outsider|non-[a-z]+|anyone|anybody|others?|someone)s?\b"
        );
        let lead = sentence.text.get(..paid_at)?;
        let met = |word: &str| {
            page.sentences
                .iter()
                .take(paid_in)
                .any(|s| s.text.contains(word))
                || lead.match_indices(word).count() > 1
        };
        let favoured = re!(
            r"\b(?:members?|patrons?|staff|students?|employees?|workers?|seniors?|pensioners?|teachers?|friends?|regulars?|holders?|cardholders?|subscribers?|residents?|volunteers?|nurses?|clubs?|children|child)\b"
        );
        let named = told
            .iter()
            .skip(1)
            .any(|(_, _, scope, _)| favoured.is_match(scope));
        if named && anyone.find(lead).is_some_and(|m| !met(m.as_str())) {
            return None;
        }
    }
    // The statements: nothing left but direction words and words of sequence.
    let allowed: Vec<&str> = UP.iter().chain(DOWN).chain(STEPS).copied().collect();
    for ((s, sentence), slate) in page.sentences.iter().enumerate().zip(&slates) {
        if sentence.asks {
            continue;
        }
        let rated = sentence.text.contains('%') || sentence.text.contains("percent");
        let fine = if rated || s == paid_in {
            clean(slate, &allowed)
        } else {
            // A statement without a step must not hint at one.
            clean(
                slate,
                &["each", "every", "all", "first", "original", "originally"],
            ) && !page::words(slate).any(|w| {
                matches!(
                    w,
                    "off"
                        | "cut"
                        | "cuts"
                        | "lower"
                        | "higher"
                        | "markup"
                        | "markdown"
                        | "sale"
                        | "coupon"
                        | "voucher"
                        | "vat"
                )
            })
        };
        if !fine {
            return None;
        }
    }
    // The question: what was paid at the start, in the money of the last price.
    let asks: Vec<&str> = page
        .sentences
        .iter()
        .zip(&slates)
        .filter(|(s, _)| s.asks)
        .map(|(_, slate)| slate.as_str())
        .collect();
    let [ask] = asks.as_slice() else {
        return None;
    };
    // "What is the list price": the price the first step sets, asked for by
    // the name that step gave it.
    if let Some(c) = re!(r"^(?:what|find|determine|calculate|work out|state)(?: is| was)? the ([a-z]+(?:-[a-z]+)*) price(?: of the [a-z]+)?(?:,? in dollars)?$").captures(ask) {
        let name = format!("{} price", c.get(1)?.as_str());
        let (s, start, scope, sign) = told.first()?;
        let first = page.sentences.iter().position(|x| x.text.contains(&name))?;
        let at = page.sentences.get(first)?.text.find(&name)?;
        // Named as what the step makes, not as what it starts from.
        let made = first == *s && (*start..start + scope.len()).contains(&at)
            && page.sentences.get(first)?.text.get(at..).is_some_and(|t| re!(r"^[a-z -]+ price(?: (?:of|for) (?:a|an|the|its|each|every) [a-z]+)?(?: at| is| was| to be)?,? (?:exactly )?(?:#|\d)").is_match(t));
        let up = Q::int(1).add(rate_of(page, *s, *start, scope)?.div(Q::int(100))?)?;
        if !made || *sign < 0 || matches!(c.get(1)?.as_str(), "cost" | "purchase" | "wholesale" | "buying") {
            return None;
        }
        let price = paid.div(factor)?.mul(up)?;
        return match page.form {
            Form::Whole => render(price, &Form::Whole),
            _ => price.mul(Q::int(100))?.whole().and_then(|_| render(price, &Form::Number)),
        };
    }
    if !clean(ask, &["exactly", "original", "originally", "had"])
        || !re!(r"\b(?:pay|paid|pays|cost|costs|charge|charged|bought|buy|purchase|purchased)\b")
            .is_match(ask)
    {
        return None;
    }
    if let Some(c) = re!(r"\b([a-z]+) price\b").captures(ask) {
        let kind = c.get(1).map_or("", |m| m.as_str());
        let bought = matches!(kind, "cost" | "purchase" | "buying" | "wholesale");
        let charged = matches!(kind, "what" | "which" | "the" | "a")
            && re!(r"\bprice\b.*\b(?:paid|pay|charge|charged)\b").is_match(ask);
        if !bought && !charged {
            return None;
        }
    }
    for c in re!(r"\bhow many ([a-z]+)\b|\bin ([a-z]+)\b").captures_iter(ask) {
        let named = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        if unit(named) != "$" && c.get(1).is_some() {
            return None;
        }
        if matches!(
            named,
            "cents" | "pence" | "euros" | "pounds" | "percent" | "thousands" | "hundreds" | "words"
        ) {
            return None;
        }
    }
    // Every other word of the question was either never used in the
    // statements or was used before the second step: a word first met
    // later (a sale, a member, a tax) asks about a later price.
    for word in page::words(ask) {
        if COMMON.contains(&word) || word.contains('#') {
            continue;
        }
        let mut first = None;
        for (s, sentence) in page.sentences.iter().enumerate() {
            if sentence.asks {
                continue;
            }
            let at = re!(r"[a-z']+")
                .find_iter(&sentence.text)
                .find(|m| {
                    let w = m.as_str().trim_matches('\'').trim_end_matches("'s");
                    w == word || same_noun(w, word)
                })
                .map(|m| m.start());
            if let Some(at) = at {
                first = Some((s, at));
                break;
            }
        }
        if first.is_some_and(|place| place >= second) {
            return None;
        }
    }
    let cost = paid.div(factor)?;
    match page.form {
        Form::Whole => render(cost, &Form::Whole),
        // A cost that is not a whole number of cents was not read right.
        _ => cost
            .mul(Q::int(100))?
            .whole()
            .and_then(|_| render(cost, &Form::Number)),
    }
}
