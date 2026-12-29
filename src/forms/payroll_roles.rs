//! The pay rules read by role: each worker's rate, the unpaid break and
//! the shifts it is taken from, and what the paid hours of each day earn.

use super::payroll::{Rules, IN_NAMES, OUT_NAMES};
use super::payroll_plans::read_plans;
use super::payroll_rest::read_rest;
use super::read::{record_words, Page};
use super::roles::{
    bare_sums, closing_words, echo_header, goal_talk, head_count, idioms, json_reply, keyed_shape,
    Shape, TURNS,
};
use super::{scaled, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "total", "payroll", "weekly", "clock-out", "clock-in", "sums", "length", "base", "ordinary",
    "normal", "standard", "pay", "gross", "wage", "wages", "earn", "earned", "hours", "shift",
    "shifts", "clock", "dollars", "paid", "timesheet", "overtime",
];

/// Words that would change what a shift earns or how the pay is written.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "hour", "hours", "hourly", "minute", "minutes", "overtime", "rate", "rates", "unpaid",
    "holiday", "holidays", "weekend", "weekends", "weekday", "weekdays", "night", "nights",
    "evening", "evenings", "midnight", "morning", "mornings", "early", "late", "premium",
    "allowance", "allowances", "tip", "tips", "tax", "taxes", "net", "bonuses", "supplement",
    "commission", "travel", "expenses", "owed", "advance", "training", "sick", "sickness",
    "absent", "absence", "absences", "unworked", "break", "breaks", "lunch", "lunches", "pause",
    "pauses", "deductions", "rule", "rules", "round", "rounds", "paid-for", "time", "times",
    "minus", "difference", "plus", "salary", "day", "days", "daily", "consecutive", "shift",
    "shifts", "per", "cent", "cents", "string", "currency", "symbol", "quarter", "ninth",
    "tenth", "seventh", "eighth", "sixth", "fifth", "fourth", "until", "before", "after",
    "each", "every", "all", "both", "count", "counts", "counted",
];

#[rustfmt::skip]
const LENGTH_NOISE: &[&str] = &[
    "lasts", "arrival", "leaving", "hour", "hours", "time", "times", "minus", "less",
    "difference", "shift", "shifts", "each", "every", "all", "any", "day", "per", "minutes",
    "between", "rule",
];

pub(super) fn read_rules<'a>(
    doc: &Doc<'a>,
    header: &[&str],
    workers: &[&'a str],
) -> Option<Rules<'a>> {
    let statements = doc.statements();
    let mut page = Page::new(&statements, record_words(workers), RISK);
    page.knows(doc.rows.first().copied());
    page.knows(SUBJECT.iter().copied());
    goal_talk(
        &mut page,
        re!(
            r"(?i)\b(?:gross|pay|wages?)\b.*\b(?:for|of|each|per|did|earn|crew|team|staff|calculation|this|the)\b|\bhow (?:much|many dollars)\b.*\bearn(?:ed)?\b|\bdo the wages\b|\b[a-z]+'s gross (?:pay|wages?)\b"
        ),
    );
    page.excuse_phrases(re!(r"(?i)\bclock(?:ed|ing)? (?:in|out)\b"));
    page.excuse_phrases(re!(
        r"(?i)\bwhen they (?:arrive|start) and when they (?:leave|finish)\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\bkicks in\b|^what remains is (?:the )?paid time$"
    ));
    page.excuse_phrases(re!(
        r"(?i)^(?:find out|work out|calculate) how much each [a-z]+ should be paid\b"
    ));
    // No break for a short shift, and no pay for the break itself.
    page.denials(re!(
        r"(?i)\b(?:or (?:less|shorter|under|fewer)|shorter shifts?|exactly [^,.;]* hours)\b[^.;]*\bno (?:deduction|break)\b|\bno (?:deduction|break) (?:is |be )?(?:made |taken )?(?:for|from) [^.;]*\bor (?:less|shorter|under|fewer)\b|\bno (?:deduction|break) otherwise\b|\b(?:longer|more|over|exceeds?)\b[^.;]*,? otherwise none\b|\bbreak (?:that |which )?(?:is not paid|we do not pay for)\b|\b(?:break|lunch|rest),? which is not paid\b"
    ));
    idioms(&mut page);
    bare_sums(&mut page);
    closing_words(&mut page);
    head_count(&mut page, workers.len());
    let rates = read_rates(&mut page, workers)?;
    // A sentence that names everyone only says who they are.
    for at in 0..page.len() {
        let text = page.text(at);
        let named = workers
            .iter()
            .filter(|w| super::roles::holds_phrase(text, w))
            .count();
        if named == workers.len() && named >= 2 && !text.bytes().any(|b| b.is_ascii_digit()) {
            for worker in workers {
                if let Some(i) = text.find(worker) {
                    page.mark(at, i, i + worker.len());
                }
            }
        }
    }
    read_length(&mut page, header)?;
    let rest = read_rest(&mut page)?;
    let plans = read_plans(doc, &mut page)?;
    page.excuse_phrases(re!(
        r"(?i)\b(?:once|after|when) (?:the|any|that) breaks?(?:'s| is| has been| comes)? (?:off|out|gone|taken (?:off|away|out)|deducted|removed|subtracted)\b"
    ));
    // How the clock is written, and that pay is before any deductions.
    echo_header(&mut page, doc);
    page.excuse_phrases(re!(
        r"(?i)\b(?:they|he|she|who|workers?|staff|people|when|and) (?:leaves?|left)\b"
    ));
    page.excuse_phrases(re!(r"(?i)\b(?:24|twenty-four)[- ]hour(?: clock| format| time)?\b|\bbefore (?:tax|taxes|deductions|any deductions|tax and deductions)\b"));
    page.excuse_phrases(re!(r"(?i)\b(?:hours? worked|(?:the )?(?:hours|times?) (?:below|above|each|they)|timesheets?|time ?sheets?|(?:list|table|record|sheet) of (?:the )?(?:shifts|hours|times)|(?:these|this week's|last week's|the week's|the|their|each|every|all|of|for|one|per|a|in) (?:shifts?|hours)|pay rules?|rules|how pay works|pay works|the times are|all times)\b"));
    for key in ["name", "person", "worker", "employee"] {
        keyed_shape(&mut page, key);
    }
    if !json_reply(&mut page, Shape::Object) {
        return None;
    }
    for at in page.places(re!(r"\bJSON\b")) {
        page.excuse(
            at,
            &[
                "each", "every", "all", "both", "week", "per", "over", "whole", "rule",
            ],
        );
    }
    for at in 0..page.len() {
        page.excuse(at, TURNS);
        page.excuse(
            at,
            &["each", "every", "all", "everyone", "both", "per", "over"],
        );
    }
    page.rest_is_idle().then_some(Rules { rest, plans, rates })
}

/// Each worker's hourly rate: every sum of money in the rules stands
/// beside one name and every name beside one sum.
fn read_rates<'a>(page: &mut Page, workers: &[&'a str]) -> Option<Vec<(&'a str, i128)>> {
    let mut rates: Vec<(&'a str, i128)> = Vec::new();
    let hourly =
        (0..page.len()).any(|at| re!(r"(?i)\b(?:hours?|hourly|hr)\b").is_match(page.text(at)));
    for at in 0..page.len() {
        let text = page.text(at);
        let sums: Vec<_> = re!(
            r"(?i)\$ ?(\d{1,4}(?:\.\d\d)?)(?:(?: an| per| each| every| a|/) ?(?:hour|hr|h)\b)?"
        )
        .captures_iter(text)
        .collect();
        if sums.is_empty() {
            continue;
        }
        let spots: Vec<(usize, usize, &'a str)> = {
            let mut all: Vec<(usize, usize, &'a str)> = Vec::new();
            for worker in workers {
                for (i, _) in text.match_indices(worker) {
                    let edge = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
                    let before = i.checked_sub(1).and_then(|j| text.as_bytes().get(j));
                    if edge(before) && edge(text.as_bytes().get(i + worker.len())) {
                        all.push((i, i + worker.len(), *worker));
                    }
                }
            }
            all.sort_unstable();
            all
        };
        if spots.len() != sums.len() {
            return None;
        }
        let name_first = spots.first()?.0 < sums.first()?.get(0)?.start();
        for (i, (spot, sum)) in spots.iter().zip(&sums).enumerate() {
            let whole = sum.get(0)?;
            // Names and sums must take turns.
            let (from, to, next) = if name_first {
                (
                    spot.1,
                    whole.start(),
                    spots.get(i + 1).map(|s| (whole.end(), s.0)),
                )
            } else {
                (
                    whole.end(),
                    spot.0,
                    sums.get(i + 1)
                        .and_then(|s| s.get(0))
                        .map(|m| (spot.1, m.start())),
                )
            };
            let between = text.get(from..to)?;
            if next.is_some_and(|(a, b)| a > b)
                || between
                    .bytes()
                    .any(|b| b.is_ascii_digit() || b == b',' || b == b';')
            {
                return None;
            }
            if rates.iter().any(|(name, _)| *name == spot.2) {
                return None;
            }
            rates.push((spot.2, scaled(sum.get(1)?.as_str(), 2)?));
            let own = text.get(spot.1..).is_some_and(|t| t.starts_with("'s"));
            page.mark(at, spot.0, spot.1 + if own { 2 } else { 0 });
            page.mark(at, whole.start(), whole.end());
        }
        page.excuse(
            at,
            &[
                "rate", "rates", "hour", "hr", "hourly", "per", "each", "every", "all", "both",
                "week", "time",
            ],
        );
    }
    (hourly && rates.len() == workers.len()).then_some(rates)
}

/// How long a shift is, where that is said: its end less its start.
fn read_length(page: &mut Page, header: &[&str]) -> Option<()> {
    // Where a text names one end of a shift, by the column or in words.
    let named = |text: &str, names: &[&str], words: &crate::harness::pattern::Regex| -> bool {
        let lower = text.to_ascii_lowercase();
        words.is_match(text)
            || header
                .iter()
                .map(|h| h.to_ascii_lowercase())
                .any(|h| names.contains(&h.as_str()) && super::roles::holds_phrase(&lower, &h))
    };
    for at in 0..page.len() {
        let text = page.text(at);
        if page.touched(at) || text.bytes().any(|b| b.is_ascii_digit()) {
            continue;
        }
        let Some(joint) = re!(r"(?i)\b(?:minus|less|subtract(?:ing|ed)?(?: from)?|difference between|from|between|take away)\b").find(text) else {
            continue;
        };
        let ending = re!(
            r"(?i)\b(?:clock(?:ed|ing|s)?[- ](?:out|off)|sign(?:ed|ing)?[- ]out|finish(?:ed|es|ing)?|end(?:s|ed|ing)?|leav(?:e|es|ing)|left|departure|stop(?:s|ped|ping)?)\b"
        );
        let starting = re!(
            r"(?i)\b(?:clock(?:ed|ing|s)?[- ](?:in|on)|sign(?:ed|ing)?[- ]in|start(?:s|ed|ing)?|begin(?:s|ning)?|arriv(?:al|e|es|ed|ing)|came)\b"
        );
        let (head, tail) = (text.get(..joint.start())?, text.get(joint.end()..)?);
        let forth = named(head, OUT_NAMES, ending) && named(tail, IN_NAMES, starting);
        let back = named(head, IN_NAMES, starting) && named(tail, OUT_NAMES, ending);
        let right = match joint.as_str().to_ascii_lowercase().as_str() {
            "minus" | "less" | "take away" if forth => true,
            "minus" | "less" | "take away" if back => return None,
            "minus" | "less" | "take away" => continue,
            // "Between start and finish", "subtract the start from the end".
            _ => named(text, OUT_NAMES, ending) && named(text, IN_NAMES, starting),
        };
        if !right {
            continue;
        }
        page.all_in(at, re!(r" = "));
        page.mark(at, joint.start(), joint.end());
        page.excuse(at, LENGTH_NOISE);
        page.excuse(at, &["clocked", "left", "leave", "start", "end", "finish"]);
    }
    Some(())
}
