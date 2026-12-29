//! The day-counting rules read by role: which days of the week count,
//! which dates are taken out, and that a range holds both its ends.

use super::read::Page;
use super::roles::{
    day_groups, echo_header, goal_talk, holds_phrase, idioms, json_reply, keyed_shape, layout_talk,
    quoted_names, unquoted, Shape,
};
use super::workdays::Rules;
use super::{calendar_places, count, weekday_index, Date, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "operates", "operate", "operation", "closure", "cover", "span", "days", "dates", "job",
    "calendar", "booking", "count", "business", "working", "worked", "schedule", "belong",
    "period", "validity",
];

/// Words that would change which days count.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "weekend", "weekends", "weekday", "weekdays", "holiday", "holidays", "today", "tomorrow",
    "yesterday", "morning", "afternoon", "evening", "night", "hour", "hours", "week", "weeks",
    "keep", "month", "months", "fortnight", "partial", "overlap", "overlapping",
];

/// Framing around a calendar fact that was checked and found true.
#[rustfmt::skip]
const FACT_NOISE: &[&str] = &[
    "if", "may", "might", "assume", "assuming", "given", "should", "when", "where", "would",
    "could", "week", "weeks", "month", "months",
];

/// Words around the days of the week that count.
#[rustfmt::skip]
const WEEK_NOISE: &[&str] = &[
    "only", "any", "also", "either", "both", "weekday", "weekdays", "week", "other", "when",
    "where", "must", "should", "except", "excluding", "apart", "than", "but",
];

/// Words around the dates that are taken out.
#[rustfmt::skip]
const HOLIDAY_NOISE: &[&str] = &[
    "public", "charged", "skip", "them", "after", "closed", "shut", "three", "two", "those",
    "out", "garage", "take", "except", "excluding", "excluded", "other", "than", "apart",
    "also", "either", "any", "when", "where", "both", "exception", "don't", "aren't", "isn't",
    "doesn't", "won't", "holiday", "holidays", "without", "but", "must", "should", "only",
    "all", "though", "although", "even", "if", "namely",
];

/// Words of a sentence that says a range holds both its ends.
#[rustfmt::skip]
const RANGE_NOISE: &[&str] = &[
    "if", "charged", "begins", "every", "those", "belong", "start", "end", "from", "to",
    "starts", "ends", "covers", "runs", "day", "inside", "fall", "until", "both", "first",
    "last", "including", "included", "inclusive", "include", "includes", "all", "between",
    "when", "where", "must", "should",
];

/// A denial in front of the days or dates it rules out.
macro_rules! denial {
    () => {
        r"(?i)(?:\bnot\b|[a-z]n't\b|\bnever\b|\bno\b|\bnobody\b|\bexcept\b|\bexcluding\b|\bapart from\b|\bother than\b|\bclosed\b|\boff\b|\bwithout\b)"
    };
}

pub(super) fn read_rules(
    doc: &Doc,
    codes: &[&str],
    years: &[i64],
    header: &[&str],
    code_at: usize,
) -> Option<Rules> {
    let statements = doc.statements();
    let names = codes.iter().map(|c| c.to_ascii_lowercase()).collect();
    let mut page = Page::new(&statements, names, RISK);
    page.knows(header.iter().copied().filter(|name| name.len() > 1));
    page.knows(SUBJECT.iter().copied());
    // The kind of day that is counted: "teaching days", "delivery days".
    let mut kinds: Vec<&str> = Vec::new();
    for hit in page.find(re!(r"(?i)\b([a-z]+) days?\b")) {
        kinds.extend(hit.get(1));
    }
    let named: Vec<&str> = kinds
        .iter()
        .filter(|kind| {
            statements
                .iter()
                .filter(|s| holds_phrase(&unquoted(s), &kind.to_ascii_lowercase()))
                .count()
                > 1
        })
        .copied()
        .collect();
    page.knows(named);
    for at in calendar_places(&mut page, years)? {
        page.excuse(at, FACT_NOISE);
    }
    // The name of a holiday beside its date, or of the day it falls on.
    let holiday_names = page.find(re!(
        r"(?i)\b(?:good friday|(?:easter|whit|clean|bank holiday|spring bank holiday) monday|easter sunday|shrove tuesday|ash wednesday|maundy thursday|holy saturday|boxing day|christmas(?: day| eve)?|new year's(?: day| eve)?|(?:labou?r|independence|memorial|thanksgiving|veterans|canada|australia|republic|national|may|ascension|constitution|founders'?|patron saint's) day|midsummer(?: day| eve)?|the (?:public |bank |local )?holiday),? \(?(?:on )?(?:\d{4}-\d{2}-\d{2})\b"
    ));
    for hit in &holiday_names {
        page.mark(hit.at, hit.start(), hit.end() - 10);
    }
    for hit in page.find(re!(concat!(r"\b", weekday!(), r",? (\d{4}-\d{2}-\d{2})\b"))) {
        let date = Date::iso(hit.get(2)?)?;
        if hit.get(1).and_then(weekday_index) != Some(date.weekday()) {
            return None;
        }
        page.mark(hit.at, hit.start(), hit.end() - 10);
    }
    // The dates on the rows are read in this one form.
    page.excuse_phrases(re!(r"\bYYYY-MM-DD\b"));
    // Days of the week: named as counting, or named as not counting.
    let mut counted: Option<[bool; 7]> = None;
    let mut barred: Option<[bool; 7]> = None;
    for at in 0..page.len() {
        let text = page.text(at);
        let mut groups = day_groups(text);
        for m in re!(r"(?i)\bweek(day|end)s?\b").find_iter(text) {
            let end = m.as_str().to_ascii_lowercase().contains("end");
            let set = [!end, !end, !end, !end, !end, end, end];
            groups.push((set, m.start(), m.end()));
        }
        for (set, start, end) in groups {
            if !page.is_unread(at, start, end) {
                continue;
            }
            let lead = text.get(..start)?;
            let lo = lead.rfind([',', ';', '(']).map_or(0, |i| i + 1);
            let denied = re!(denial!()).find(lead.get(lo..)?);
            // "Sundays are never charged" denies after the name.
            let after = text.get(end..)?;
            let after_denied = re!(r"(?i)^(?: (?:is|are))? (?:not|never) (?:charged|counted|worked|included|paid|billed)\b").find(after);
            if let Some(m) = after_denied {
                page.mark(at, end, end + m.end());
            }
            let slot = if denied.is_some() != after_denied.is_some() {
                &mut barred
            } else {
                &mut counted
            };
            if slot.is_some_and(|known| known != set) {
                return None;
            }
            *slot = Some(set);
            page.mark(at, start, end);
            if let Some(m) = denied {
                page.mark(at, lo + m.start(), lo + m.end());
            }
            page.excuse(at, WEEK_NOISE);
        }
    }
    let week = match (counted, barred) {
        (Some(week), None) => week,
        (None, Some(out)) => out.map(|day| !day),
        (Some(week), Some(out)) if out.iter().zip(week).all(|(o, w)| *o != w) => week,
        _ => return None,
    };
    if !week.contains(&true) {
        return None;
    }
    // Every other date in the rules is a day taken out.
    let mut holidays: Vec<Date> = Vec::new();
    let mut holiday_places = Vec::new();
    for hit in page.find(re!(r"\b\d{4}-\d{2}-\d{2}\b")) {
        let text = page.text(hit.at);
        let before = text.get(..hit.start())?.to_ascii_lowercase();
        let after = text.get(hit.end()..)?.to_ascii_lowercase();
        let bound = [
            "from ", "since ", "until ", "till ", "after ", "before ", "by ", "to ",
        ]
        .iter()
        .any(|lead| before.ends_with(lead));
        let undone =
            re!(r"^(?:,| and| or)? (?:(?:is|are|was|were) not|isn't|aren't)\b").is_match(&after);
        // The sentence must take the day out itself, or name a kind of
        // day that another sentence takes out.
        let cue = re!(
            r"(?i)(?:\b(?:closed|closes|shut|shuts|except(?:ion|ing)?|excluding|excluded|other than|apart from|not|no|nobody|off|unavailable)\b|[a-z]n't\b)"
        )
        .is_match(text)
            || (re!(r"(?i)\b(?:holidays?|closures?)\b").is_match(text)
                && statements.iter().any(|s| {
                    re!(r"(?i)(?:\bnot\b|[a-z]n't\b|\bexcept\b|\bexcluding\b|\bother than\b|\bapart from\b)[^.;]{0,40}\b(?:holidays?|closures?)\b").is_match(s)
                }));
        let date = Date::iso(hit.get(0)?)?;
        // "It did work on this day" keeps the day in.
        let worked = re!(r"\b(?:did|does|do|is|are|was|were) (?:also |still )?(?:work(?:ing|ed)?|open|trading|teach(?:ing)?|run(?:ning)?)(?: as (?:usual|normal))? on (?:the )?(?:[\d-]{10}(?:,| and| or|, and)? (?:on )?)*$").is_match(&before)
            && !re!(r"\b(?:nobody|no one|no-one|neither|nor|no [a-z]+) (?:did|does|is|was|were|are) [^.;,]*$").is_match(&before);
        if bound || undone || worked || !cue || holidays.contains(&date) {
            return None;
        }
        holidays.push(date);
        page.mark(hit.at, hit.start(), hit.end());
        if !holiday_places.contains(&hit.at) {
            holiday_places.push(hit.at);
        }
    }
    for at in holiday_places {
        // "These never count", said of the dates just listed.
        page.all_in(
            at + 1,
            re!(r"(?i)^(?:these|those)(?: days| dates)? (?:never|do not|don't) count$"),
        );
        // A stated number of such days must be the number listed.
        for hit in page.all_in(
            at,
            re!(concat!(
                r"(?i)\b",
                num!(),
                r" (?:[a-z']+ ){0,3}?(?:holidays?|days?|dates?|closures?)\b"
            )),
        ) {
            if hit.get(1).and_then(count) != i64::try_from(holidays.len()).ok() {
                return None;
            }
        }
        page.excuse(at, HOLIDAY_NOISE);
    }
    // A range holds its first day and its last.
    let both = page.all(re!(
        r"(?i)\b(?:both (?:[a-z]+ ){0,10}?(?:included|inclusive|count(?:ed|s)?|part)|inclusive(?: of both)?|(?:up to|through|to) and including|including both|includes? both|both end points(?: of the [a-z]+)?|both (?:ends?|dates|days|of them|of those)\b[^.;]{0,20}?\b(?:count(?:ed)?|included|inclusive)|both (?:ends?|dates|days) inclusive)\b"
    ));
    // The first and the last day named in full, each as part of the range.
    let spelled = page.places(re!(
        r"(?i)^the first day and the last day of (?:a|an|each|the) [a-z]+ are both part of it$|^(?:a|an|each|every|both) .*\b(?:covers|starts? on|begins? on|runs from|the first day and the last day of)\b.*\b(?:start|first|from|begin)[a-z]* (?:date|day)\b.*\b(?:end|last|until|to)[a-z]* (?:date|day)\b|^both the [a-z]+ date and the [a-z]+ date belong to the [a-z]+$|^count both of those days$|^count the first day and the last day(?: too| as well| also)?$|^the first and the last day of [a-z]+ are [a-z]+ if they are [a-z]+ days$"
    ));
    for at in spelled {
        if !re!(r"(?i)\b(?:not|before|after|except|but|only|exclud\w*)\b|n't\b")
            .is_match(page.text(at))
        {
            page.serve(at);
            page.excuse(at, RANGE_NOISE);
        }
    }
    for hit in both {
        page.excuse(hit.at, RANGE_NOISE);
    }
    // Column names say where a range starts and ends, nothing more.
    let heads: Vec<String> = header
        .iter()
        .flat_map(|h| h.split(|c: char| !c.is_ascii_alphabetic()))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let heads: Vec<&str> = heads.iter().map(String::as_str).collect();
    for at in 0..page.len() {
        page.excuse(at, &heads);
        page.excuse(at, &["count"]);
    }
    quoted_names(&mut page, header);
    keyed_shape(&mut page, header.get(code_at)?);
    goal_talk(
        &mut page,
        re!(
            r"(?i)\bhow many\b.*\bdays?\b|\b(?:number|count) of\b.*\bdays?\b|\b(?:count|total|work out|calculate) (?:up )?(?:the |all )?(?:[a-z]+ )?days (?:in|for|of|per|each|on)\b|\bdays (?:per|for each|in each)\b|\bcounting (?:[a-z]+ )?days$|\bdays (?:are|be) to be counted (?:for|per|in) (?:each|every)\b"
        ),
    );
    page.excuse_phrases(re!(
        r"(?i)\bwe will actually be\b|\b(?:falls?|inside|within) (?:in |inside |within )?each\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)^the key is the [a-z]+ (?:code|name|id) and the value is the number of (?:[a-z]+ )?days$"
    ));
    page.excuse_phrases(re!(
        r"(?i)\bwhatever the day of the week\b|\bon how many days was the [a-z]+ open\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\b(?:values|totals|numbers)(?: are|:| should be| must be)? (?:the )?(?:whole numbers|integers|numbers)\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\bwas out\b|\bif they fall on one of (?:those|these)\b|\bdoes (?:each|every|the) [a-z]+ last\b|\bthe first and (?:the )?last days? of (?:each|every|the|\d+|[a-z]+)\b|\bits (?:first|last) day of [a-z]+\b|^we're off (?:for [A-Z][a-z]+ )?on\b"
    ));
    // Days named as closed; a denial of a closed day stays open.
    page.denials(re!(
        r"(?i)\bday is [^.;]*\bthat is not (?:one of |an? |the |on )|\d{4}-\d\d-\d\d[^.;]*\b(?:(?:it|those|these|they)(?: two| three)?(?: days| dates)?|holidays|closures|and) (?:is|are) not (?:one\b|charged\b|counted\b|(?:working|lesson|business|teaching|school|chargeable|trading) days\b)|\b(?:do|does|did) not work on \d{4}-|\bbut not on [^.;]*\d{4}-|\b(?:nobody|no one) (?:works?|worked|is working) on\b|\b(?:there (?:is|was|were|are|will be) )?no [a-z]+ (?:(?:is|are|was|were) made |takes? place )?on \d{4}-|\d{4}-[^.;]* on which no [a-z]+ (?:takes? place|are made)\b|\bdo not count (?:those|these|them)\b"
    ));
    idioms(&mut page);
    echo_header(&mut page, doc);
    layout_talk(&mut page);
    (json_reply(&mut page, Shape::Object) && page.rest_is_idle())
        .then_some(Rules { week, holidays })
}
