//! The notice rules read by role: the day the count is made on, whose
//! notice it is, how the date is written, and the charge with its rates
//! and ceiling.

use super::notice::Rules;
use super::notice_date::read_style;
use super::read::{record_words, Page};
use super::roles::{closing_words, echo_header, goal_talk, idioms, layout_talk, TURNS};
use super::{calendar_places, plain, scaled, Date, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "date", "today", "unpaid", "outstanding", "expired", "expiry", "payment", "brackets",
    "braces", "curly", "past", "due", "pay", "days", "overdue", "reminder", "chase", "chaser",
    "owe", "owed", "fine", "fee", "charge", "send", "template", "placeholder", "gap", "field",
    "formatting", "rates", "loan", "late",
];

/// Words that would change whose notice it is, what it holds or what
/// the charge comes to.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "least", "fewest", "shortest", "latest", "newest", "smallest", "lowest", "recent",
    "recently", "next", "minus", "subtract", "less", "plus", "flat", "minimum", "grace", "week",
    "weeks", "weekly", "month", "months", "monthly", "hour", "hours", "weekend", "weekends",
    "weekday", "weekdays", "working", "business", "round", "rounded", "nearest", "whole",
    "half", "double", "doubles", "doubled", "twice", "discount", "each", "every", "all", "both",
    "also", "additionally", "then", "before", "after", "since", "until", "json", "quote",
    "quotes", "quoted", "uppercase", "lowercase", "capitals", "capitalise", "capitalize",
    "subject", "signature", "sign", "add", "append", "prepend", "prefix", "line", "lines",
    "array", "object", "markdown", "code", "translate", "everyone", "everybody", "others",
    "total", "sum", "combined", "together", "separately", "top", "yesterday", "tomorrow",
    "compound", "compounds", "percent", "interest-free", "tax", "vat", "deposit", "refund",
    "initial", "further", "thereafter", "afterwards", "beyond", "above", "over", "exceed",
    "exceeds", "more", "maximum", "cap", "capped", "limit", "ceiling",
];

/// Framing around a calendar fact that was checked and found true.
#[rustfmt::skip]
const FACT_NOISE: &[&str] = &[
    "if", "may", "might", "assume", "assuming", "given", "should", "when", "where", "would",
    "could", "month", "months", "both", "each", "all", "also",
];

/// Words around a rate, its tiers and its ceiling.
#[rustfmt::skip]
const RATE_WORDS: &[&str] = &[
    "if", "type", "payable-by", "lasts", "builds", "replacing", "expired", "issued", "each",
    "every", "all", "both", "when", "where", "must", "should", "always", "total", "more",
    "until", "also", "then", "further", "whole", "maximum", "cap", "limit", "ceiling", "over",
    "above", "beyond", "exceed", "exceeds", "but", "however", "though", "although", "never",
    "not", "no", "cannot", "only", "after", "line", "under", "on",
];

/// Words around the day the count is made on and how days are counted.
#[rustfmt::skip]
const DAY_NOISE: &[&str] = &[
    "line", "choose", "pick", "payable-by", "lasts", "builds", "replacing", "expired", "issued",
    "each", "every", "all", "when", "where", "must", "should", "if", "assume", "assuming",
    "given", "always", "also", "then", "only",
];

/// Words that only say the filled-in text is the whole reply.
const FRAME: &[&str] = &[
    "reply", "answer", "respond", "output", "must", "only", "exactly", "just", "solely", "merely",
];

macro_rules! dollars {
    () => {
        r"\$(\d{1,6}(?:\.\d\d)?)"
    };
}

/// The template, the column the notice is addressed by, and the rules.
pub(super) fn read<'a>(
    doc: &Doc<'a>,
    header: &[&'a str],
    body: &[Vec<&'a str>],
    date_at: usize,
) -> Option<(&'a str, usize, Rules<'a>)> {
    // The template is the one line with fields in braces.
    let mut template: Option<&'a str> = None;
    let mut prose = Vec::new();
    for block in &doc.prose {
        let mut kept = Vec::new();
        for line in block {
            if line.contains('{') {
                if template.replace(*line).is_some() {
                    return None;
                }
            } else {
                kept.push(*line);
            }
        }
        prose.push(kept);
    }
    let template = template?;
    // A label, bullet or quote mark on the line would end up in the reply.
    let lead = template.split('{').next()?;
    let framed = |c: char| matches!(c, '"' | '\'' | '`' | '-' | '*' | '>' | '|');
    if lead.contains(':')
        || template.starts_with(framed)
        || template.ends_with(['"', '\'', '`', '|'])
        || !template.contains('}')
    {
        return None;
    }
    let keys: Vec<String> = re!(r"\{([^{}]*)\}")
        .captures_iter(template)
        .filter_map(|c| c.get(1))
        .map(|m| plain(m.as_str()))
        .collect();
    let rest = Doc {
        prose,
        rows: doc.rows.clone(),
    };
    let statements = rest.statements();
    let keyed = |at: usize| {
        header.get(at).is_some_and(|h| {
            let h = plain(h);
            keys.iter()
                .any(|k| *k == h || k.strip_suffix(" date") == Some(h.as_str()))
        })
    };
    // Names are the cells the template does not copy in as they stand.
    let mut naming: Vec<&str> = Vec::new();
    for row in body {
        for (at, cell) in row.iter().enumerate() {
            if at != date_at && !keyed(at) {
                naming.push(cell);
            }
        }
    }
    let mut page = Page::new(&statements, record_words(&naming), RISK);
    page.knows(doc.rows.first().copied());
    page.knows(SUBJECT.iter().copied());
    let mut years = Vec::new();
    for row in body {
        let year = Date::iso(row.get(date_at)?)?.year;
        if !years.contains(&year) {
            years.push(year);
        }
    }
    let dated = plain(header.get(date_at)?);
    let dated = dated.strip_suffix(" date").unwrap_or(&dated).to_string();
    for at in calendar_places(&mut page, &years)? {
        page.excuse(at, FACT_NOISE);
    }
    // How days are counted: the day of the count minus the record's date,
    // whichever of the two is named first.
    for hit in page.find(re!(
        r"(?i)\b(?:today|now|today's date|(?:the )?(?:reference|calculation|current|present|as-of) date|the date of (?:the )?calculation|that date|that day|\d{4}-\d{2}-\d{2}) (?:minus|less|-) (?:the |its |their |that |each |his |her )?([a-z][a-z -]*)"
    )) {
        let taken = plain(hit.get(1)?);
        let named = taken.strip_prefix(dated.as_str())?;
        if !(named.is_empty() || named.starts_with(' ')) {
            return None;
        }
        // The date stays unread so that it is found as the day below.
        let text = page.text(hit.at);
        let sign = re!(r"(?i) (?:minus|less|-) ").find_at(text, hit.start())?;
        page.mark(hit.at, sign.start(), sign.end());
        page.all_in(hit.at, re!(r" = "));
        page.excuse(hit.at, DAY_NOISE);
    }
    for hit in page.find(re!(
        r"(?i)\b(?:(?:taking|take|subtracting|subtract|deducting)(?: away)? (?:the |its |their |his |her )?([a-z][a-z -]*?)(?: date)?(?: away)? from|(?:counting|counted|count|running|measured) (?:from (?:the |its |their |his |her )?([a-z][a-z -]*?)(?: date)? )?(?:up )?to) (?:today|\d{4}-\d{2}-\d{2})\b"
    )) {
        let taken = hit.get(1).or(hit.get(2)).map(plain);
        if taken.is_some_and(|t| t.strip_suffix(" date").unwrap_or(&t) != dated) {
            return None;
        }
        let lead = hit.get(0)?.trim_end_matches(|c: char| c != ' ').len();
        page.mark(hit.at, hit.start(), hit.start() + lead.saturating_sub(1));
        page.excuse(hit.at, DAY_NOISE);
    }
    // Every date in the rules is the day the count is made on.
    let mut today: Option<Date> = None;
    for at in 0..page.len() {
        let text = page.text(at);
        for m in re!(r"\b\d{4}-\d{2}-\d{2}\b").find_iter(text) {
            let day = Date::iso(m.as_str())?;
            let lead = text.get(..m.start())?.to_ascii_lowercase();
            let bound = re!(
                r"\b(?:from|since|before|after|until|till|by|between|and|or|through|to) (?:the )?$"
            )
            .is_match(&lead);
            if (bound
                && page.is_unread(
                    at,
                    lead.len().saturating_sub(2),
                    lead.len().saturating_sub(1),
                ))
                || today.is_some_and(|known| known != day)
            {
                return None;
            }
            today = Some(day);
            page.mark(at, m.start(), m.end());
            page.excuse(at, DAY_NOISE);
        }
    }
    let today = today?;
    // The charge: every sum of money is a rate per day or the ceiling.
    let mut rate_hits: Vec<(usize, usize, i128)> = Vec::new();
    let mut cap: Option<i128> = None;
    for at in 0..page.len() {
        let text = page.text(at);
        for c in re!(dollars!()).captures_iter(text) {
            let (whole, sum) = (c.get(0)?, scaled(c.get(1)?.as_str(), 2)?);
            let lead = text.get(..whole.start())?;
            let tail = text.get(whole.end()..)?;
            let capped = re!(
                r"(?i)\b(?:subject to (?:an? |the )?)?(?:capped at|cap (?:of|is|at)|(?:maximum|max)(?: (?:charge|fee|fine|penalty|surcharge|amount|total))?(?: of| is|:)?|at most|limit (?:of|is)|ceiling (?:of|is)|limited to|tops out at|maxes out at|maxing out at|stops? (?:growing |rising |increasing |climbing |building )?at|up to|(?:never|not?|nobody|no one|cannot|can't|won't|will not|must not|may not|doesn't|does not)(?: [a-z]+){0,3} (?:more than|exceed(?:ing)?|above|over|beyond|higher than|past)|not exceeding|reach(?:es|ed)?|hits?) (?:an? |the )?$"
            )
            .find(lead);
            let named = re!(r"(?i)^ (?:maximum|cap|limit|ceiling)\b").find(tail);
            let rated = re!(
                r"(?i)^(?: [a-z]+){0,5}? (?:(?:per|for each|for every|a|each|every)(?: (?:overdue|late|extra|additional|calendar|full|further|single))? day|daily)\b"
            )
            .find(tail);
            // "Charge per day overdue: gold $1, silver $2."
            let ahead = re!(
                r"(?i)^[^$.;]*\b(?:(?:per|for each|for every) (?:overdue |late )?day|daily)\b[^$.;]*(?::| is| are|,)[^$;]*(?:\$[\d.]+,?[^$;:]*)*$"
            )
            .find(lead);
            if capped.is_some() || named.is_some() {
                if cap.replace(sum).is_some() {
                    return None;
                }
                if let Some(m) = capped {
                    page.mark(at, m.start(), m.end());
                }
                if let Some(m) = named {
                    page.mark(at, whole.end() + m.start(), whole.end() + m.end());
                }
            } else if ahead.is_some() && rated.is_none() {
                rate_hits.push((at, whole.start(), sum));
            } else {
                let m = rated?;
                // Only the unit is taken; words before it are weighed.
                let unit = re!(r"(?i)(?:per|for each|for every|a|each|every|daily)\b[a-z ]*$")
                    .find(m.as_str())?;
                page.mark(at, whole.end() + unit.start(), whole.end() + unit.end());
                rate_hits.push((at, whole.start(), sum));
            }
            page.mark(at, whole.start(), whole.end());
            page.excuse(at, RATE_WORDS);
        }
    }
    for (at, _, _) in &rate_hits {
        page.all_in(*at, re!(r"(?i)\b(?:per (?:overdue |late )?day|daily)\b"));
    }
    let mut rates: Vec<(Option<&'a str>, i128)> = Vec::new();
    let mut tier_at = None;
    if let [(_, _, sum)] = rate_hits.as_slice() {
        rates.push((None, *sum));
    } else {
        // The tier column is the one whose values each sit beside a rate.
        let spots: Vec<(usize, usize)> = rate_hits.iter().map(|h| (h.0, h.1)).collect();
        for at in (0..header.len()).filter(|at| *at != date_at) {
            let mut values: Vec<&'a str> = Vec::new();
            for row in body {
                let cell = *row.get(at)?;
                if !values.contains(&cell) {
                    values.push(cell);
                }
            }
            let text_has = |value: &str| statements.iter().any(|s| s.contains(value));
            if values.len() != rate_hits.len() || !values.iter().all(|v| text_has(v)) {
                continue;
            }
            let mut tiers: Vec<((usize, usize), &'a str)> = Vec::new();
            for value in values {
                let places = page.take_literal(value);
                let [place] = places.as_slice() else {
                    return None;
                };
                tiers.push((*place, value));
            }
            if tier_at.replace(at).is_some() {
                return None;
            }
            tiers.sort();
            let tier_first = tiers.first()?.0 < *spots.first()?;
            for (i, ((place, value), hit)) in tiers.iter().zip(&rate_hits).enumerate() {
                let spot = (hit.0, hit.1);
                let next_tier = tiers.get(i + 1).map(|t| t.0);
                let next_rate = spots.get(i + 1).copied();
                let ordered = if tier_first {
                    *place < spot && next_tier.is_none_or(|n| spot < n)
                } else {
                    spot < *place && next_rate.is_none_or(|n| *place < n)
                };
                if !ordered {
                    return None;
                }
                rates.push((Some(*value), hit.2));
            }
        }
        tier_at?;
    }
    let two_decimals = !page
        .all(re!(
            r"(?i)\b(?:two|2) (?:decimals|decimal places|decimal digits|digits after the (?:decimal )?point|places after the (?:decimal )?point)\b|\bto the cent\b|\bdollars and cents\b"
        ))
        .is_empty();
    // Whose notice: the record that is overdue the longest.
    macro_rules! late {
        () => {
            r"(?:past due|overdue|late|outstanding|unpaid|owing|due|out|behind|unreturned|delinquent|missing|pending|open|unsettled|kept|held|expired|lapsed)"
        };
    }
    let chosen = [
        re!(concat!(
            r"(?i)\b",
            late!(),
            r"(?: for| by)? the (?:longest|most|greatest number of|largest number of|highest number of)(?: time| days| period| while)?\b"
        )),
        re!(concat!(
            r"(?i)\b(?:the )?(?:longest|most|furthest|farthest)[- ]",
            late!(),
            r"\b"
        )),
        re!(
            r"(?i)\b(?:the )?(?:furthest|farthest|longest|most|greatest number of|largest number of)(?: days)? (?:past|beyond|behind|over) (?:its|the|their|his|her) [a-z -]+? date\b"
        ),
        re!(
            r"(?i)\b(?:further|longer|more days) (?:past|beyond|behind) (?:its|the|their|his|her) [a-z -]+? date than any other\b"
        ),
        re!(r"(?i)\bthe (?:earliest|oldest) [a-z -]+? date\b"),
        re!(concat!(
            r"(?i)\bthe (?:most|greatest number of|largest number of|highest number of) days (?:",
            late!(),
            r"|past)\b"
        )),
        re!(
            r"(?i)\b(?:due|should have|supposed|meant|expected)\b[a-z ]{0,40}? the longest(?: time)? ago\b"
        ),
    ];
    let mut picked = false;
    for pattern in chosen {
        for hit in page.all(pattern) {
            picked = true;
            page.excuse(hit.at, &["all", "every", "each", "over", "more", "total"]);
        }
    }
    if !picked {
        return None;
    }
    let style = read_style(&mut page, &dated)?;
    // Framing: the parts to fill in and the reply that holds nothing else.
    page.excuse_phrases(re!(
        r"(?i)\b(?:each|every|all(?: of)?(?: the)?|both) (?:parts?|placeholders?|fields?|blanks?|gaps?|slots?|bracketed|braced|curly|items? in|things? in|names? in|words? in)\b|\b(?:use|with|by) (?:only |just )?(?:the|their|his|her|its) first name(?: only)?\b|\bthen (?:give|send|show|return|reply)\b"
    ));
    closing_words(&mut page);
    page.excuse_phrases(re!(r"(?i)\bnothing but\b"));
    page.excuse_phrases(re!(
        r"(?i)\bthe (?:whole|entire|complete) (?:reply|answer|response|output)\b"
    ));
    // The sum is called by the name the template gives it.
    for name in re!(r"\$\{([^{}]+)\}").captures_iter(template) {
        for at in 0..page.len() {
            page.excuse(at, &[name.get(1)?.as_str()]);
        }
    }
    page.excuse_phrases(re!(
        r"(?i)\b(?:(?:has|have|is|are|was|were|had)(?: still)? not(?: yet)?|hasn't|haven't|isn't|aren't)(?: yet)? (?:come (?:back|home)|(?:been )?(?:returned|given back|brought back|handed back|paid|settled)|turned up)\b|\balways (?:uses?|sends?|writes?)\b|\b(?:writes?|start|starts|begins?) first(?: to| with)?\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\b(?:only |just )?(?:the |this )?(?:completed |finished |filled-in )?(?:text|message|reminder|notice|letter|template)(?: itself)?(?:,? (?:only|alone|completed|please))?$|\b(?:reply|answer|output)(?: should| must)? be the (?:completed|finished)\b|\bonly the (?:completed|finished|filled-in|message|text|reminder|notice|letter)\b|\bsend back\b|\b(?:fill|filled|filling) in\b|^(?:please )?draft (?:the|a|an)\b|\bwrite one (?:reminder|notice|message|letter)\b|\b(?:always )?two decimals?(?: places)?\b|^(?:choose|pick) the\b|\bfor each line$|\bsend me only the filled-in message$|\bdate of the notice minus\b|^use this(?: and)?\b|\bcopy the (?:note|text|message|letter|template) below\b|\bfor that (?:person|pupil|customer|client|member|borrower|reader|holder|renter)\b|\breplac(?:e|ing) (?:each|every) (?:placeholder|field|gap)\b|\bneeds? a nudge\b|\bhas had (?:something|their [a-z]+)(?: out)?\b"
    ));
    goal_talk(
        &mut page,
        re!(
            r"(?i)\b(?:fill|complete|draft|write|produce|prepare|chase|issued|copy|filled-in)\b.*\b(?:reminder|notice|message|letter|text|template|chaser)\b"
        ),
    );
    page.excuse_phrases(re!(
        r"(?i)^(?:please )?(?:use this|fill (?:in )?this text) and (?:fill in the gaps|give me)\b|^template(?: \(output)?\b|\balways two decimals?(?: places)?$|^formatting(?: and rates)?$"
    ));
    page.excuse_phrases(re!(
        r"(?i)^(?:please )?(?:(?:reply|answer|respond) with|your (?:reply|answer) (?:should|must) be|output:?|give me|send(?: back)?) (?:only |just )?(?:the|this) (?:(?:completed|finished|filled-in) )?(?:text|message|reminder|notice|letter|template)(?:,? (?:only|alone|completed|and nothing (?:else|more)|please))?$|^(?:the )?[a-z]+ template$|\bonly the completed text should be returned\b"
    ));
    for at in page.places(re!(r"(?i)^always two decimal")) {
        page.gloss(at, &["always"]);
    }
    page.excuse_phrases(re!(r"(?i)\bis badly\b|\bhas had something\b"));
    page.excuse_phrases(re!(
        r"(?i)\b(?:the )?current date\b|\bfor the [a-z]+ concerned$"
    ));
    page.excuse_phrases(re!(
        r"(?i)^some (?:of the )?[a-z]+(?: in the table)? (?:have|did) not (?:been )?(?:returned?|bring|brought)(?: (?:their|the) [a-z]+)?(?: back)?(?: in time)?$"
    ));
    idioms(&mut page);
    echo_header(&mut page, doc);
    layout_talk(&mut page);
    for at in 0..page.len() {
        page.excuse(at, TURNS);
        page.excuse(at, FRAME);
    }
    // The person is the column of names, as a rule the one the template
    // does not call by its heading.
    let named = |at: &usize| {
        body.iter().all(|row| {
            row.get(*at).is_some_and(|cell| {
                let words: Vec<&str> = cell.split(' ').collect();
                words.len() >= 2
                    && words.iter().all(|w| {
                        w.starts_with(|c: char| c.is_ascii_uppercase())
                            && w.bytes()
                                .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'\'')
                    })
            })
        })
    };
    let free: Vec<usize> = (0..header.len())
        .filter(|at| *at != date_at && Some(*at) != tier_at)
        .collect();
    let (called, unused): (Vec<usize>, Vec<usize>) = free.into_iter().partition(|at| keyed(*at));
    // A column that is in no rule may still say that a record is settled.
    let telling = re!(
        r"(?i)\b(?:status|state|returned|paid|settled|closed|done|notes?|remarks?|comments?|extension|extended|exempt|waived|reminded)\b"
    );
    if unused
        .iter()
        .any(|at| header.get(*at).is_none_or(|h| telling.is_match(&plain(h))))
    {
        return None;
    }
    let people: Vec<usize> = unused.into_iter().filter(named).collect();
    let people = if people.is_empty() {
        called.into_iter().filter(named).collect()
    } else {
        people
    };
    let [person_at] = people.as_slice() else {
        return None;
    };
    if !page.rest_is_idle() {
        return None;
    }
    Some((
        template,
        *person_at,
        Rules {
            today,
            style,
            rates,
            tier_at,
            cap,
            two_decimals,
        },
    ))
}
