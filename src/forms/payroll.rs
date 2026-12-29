//! Weekly gross pay from clocked shifts, unpaid breaks and overtime rules.

use super::read::{record_words, Hit, Page};
use super::{cents_number, scaled, table, weekday_index, Doc, ASKING};

/// How the paid minutes of one shift are priced on a kind of day.
#[derive(Clone, Copy)]
enum Plan {
    /// Every paid hour at this multiple of the rate, in hundredths.
    Flat(i128),
    /// Plain rate up to these paid minutes, then this multiple.
    Overtime(i64, i128),
}

struct Rules<'a> {
    /// A shift past this many minutes loses the break minutes; the flag
    /// says whether a shift of exactly that length loses them too.
    rest: Option<(i64, bool, i64)>,
    plans: Vec<([bool; 7], Plan)>,
    rates: Vec<(&'a str, i128)>,
}

/// A pay multiple as one capture group.
macro_rules! multiple {
    () => {
        r"(\d(?:\.\d{1,2})?(?: times|x)?|one and a half times|one and a quarter times|two and a half times|time and a half|time-and-a-half|double time|double|twice|triple|treble|three times)"
    };
}

/// The words between hours and what they are paid.
macro_rules! paid_at {
    () => {
        r"(?:(?:earns?|(?:are|is) paid|(?:are|is) charged|gets?|pays?|are|is|count|counts|go|goes)(?: at)?|at)"
    };
}

/// The plain rate, however it is described.
macro_rules! rate {
    () => {
        r"(?:the |that |their )?(?:(?:normal|usual|standard|base|basic|regular|ordinary|plain|flat) )?(?:hourly )?rate"
    };
}

const DAY_WORDS: &[&str] = &[
    "unpaid",
    "owed",
    "unworked",
    "weekday",
    "weekdays",
    "weekend",
    "weekends",
    "holiday",
    "holidays",
    "overtime",
    "night",
    "nights",
    "tip",
    "tips",
    "tax",
    "allowance",
];

const BREAK_WORDS: &[&str] = &[
    "break",
    "include",
    "includes",
    "included",
    "carry",
    "carries",
    "which",
    "automatically",
    "shift",
    "take",
    "taken",
    "takes",
    "meal",
    "lunch",
    "rest",
    "tea",
    "pause",
    "have",
    "has",
    "long",
    "lasting",
    "lasts",
    "run",
    "runs",
    "running",
    "work",
    "worked",
    "time",
    "length",
    "counted",
    "get",
    "gets",
    "pay",
    "paid",
    "hours",
    "come",
    "comes",
    "cut",
    "applies",
    "apply",
];

const REPLY_WORDS: &[&str] = &[
    "number", "gross", "pay", "week", "dollars", "worker", "person", "employee", "each",
    "earnings", "wage", "weekly", "staff", "member", "total", "everyone",
];

const IN_NAMES: &[&str] = &[
    "in", "start", "starts", "begin", "clock-in", "clock in", "from", "on", "arrive", "arrival",
];
const OUT_NAMES: &[&str] = &[
    "out",
    "finish",
    "end",
    "ends",
    "clock-out",
    "clock out",
    "to",
    "off",
    "leave",
    "stop",
];

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.get(1).is_some_and(|row| {
        row.matches(':').count() == 2 && re!(r"\d{2}:\d{2}\s*[,;|\t]\s*\d{2}:\d{2}").is_match(row)
    })
}

/// A pay multiple in hundredths.
fn multiple(text: &str) -> Option<i128> {
    let text = text.to_ascii_lowercase();
    let value = match text.as_str() {
        "twice" | "double" | "double time" => 200,
        "triple" | "treble" | "three times" => 300,
        "time and a half" | "time-and-a-half" | "one and a half times" => 150,
        "one and a quarter times" => 125,
        "two and a half times" => 250,
        other => {
            let digits = other
                .strip_suffix(" times")
                .or(other.strip_suffix('x'))
                .unwrap_or(other);
            scaled(digits, 2)?
        }
    };
    (100..=1000).contains(&value).then_some(value)
}

/// Hours with up to two decimals, as whole minutes.
fn minutes(hours: &str) -> Option<i64> {
    let scaled = scaled(hours, 2)?.checked_mul(60)?;
    (scaled % 100 == 0)
        .then(|| i64::try_from(scaled / 100).ok())
        .flatten()
}

/// The weekdays a phrase covers, from the hit that found it.
fn span(hit: &Hit, from: usize, to: usize) -> Option<[bool; 7]> {
    let (from, to) = (weekday_index(hit.get(from)?)?, weekday_index(hit.get(to)?)?);
    let mut week = [false; 7];
    let mut day = from;
    loop {
        *week.get_mut(day)? = true;
        if day == to {
            return Some(week);
        }
        day = (day + 1) % 7;
    }
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let sentences = doc.sentences();
    let rows = doc.rows.get(1..)?;
    let mut page = Page::new(&sentences, record_words(rows), DAY_WORDS);
    // Hourly rates, one per name.
    let mut rates: Vec<(&str, i128)> = Vec::new();
    for hit in page.all(re!(
        r"\b([A-Z][A-Za-z'-]*)(?: earns| gets| is paid| makes| is on| on| at|:| -| =)? \$(\d{1,4}(?:\.\d\d)?)(?: (?:an|per|each) hour)?\b"
    )) {
        let name = hit.get(1)?;
        if rates.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return None;
        }
        rates.push((name, scaled(hit.get(2)?, 2)?));
    }
    // How long a shift is.
    page.take(re!(r"(?i)\b(?:clock-out|clocking-out|finish|finishing|end|ending|out|leaving|stop)(?: time)? (?:minus|less) (?:its |the |their )?(?:clock-in|clocking-in|start|starting|in|begin|beginning|arrival)(?: time)?\b"));
    // The unpaid break on long shifts.
    let short = if let Some(hit) = page.take(re!(r"(?i)\b(?:(?:an?|any) )?shifts? (?:(?:of|lasting|that is|that are|that last|that lasts) )?(?:exactly )?(\d{1,2}(?:\.\d{1,2})?) hours?(?: exactly)?,? or (?:less|shorter|under|fewer),? (?:has|have|lose|loses|get|gets|is|are|incur|incurs|carry|carries|see|sees) (?:no|nothing|not)(?: (?:deduction|break|deducted|reduced|docked|unpaid break))?\b")) {
        Some(minutes(hit.get(1)?)?)
    } else {
        None
    };
    let mut rest = None;
    if let Some(hit) = page.take(re!(r"(?i)\b(?:(?:if|when|where|for) )?(?:(?:an?|any|each|every) )?shifts? (?:(?:that|which) )?(?:(?:is|are|lasts?|lasting|runs?|running|goes|going|of|worked|working) )*(?:for )?(?:(longer than|more than|over|above|exceeding|in excess of|beyond|greater than)|(at least|not less than)) (\d{1,2}(?:\.\d{1,2})?) hours?\b")) {
        let limit = minutes(hit.get(3)?)?;
        let cut = page.take_in(hit.at, re!(r"(?i)\b(\d{1,3})[- ]minutes?\b"))?;
        // The words around the minutes must make them an unpaid break.
        let need = ["unpaid|deduct|deducted|docked|subtracted|removed|off|lose|lost|deduction"];
        if !page.bag_in(hit.at, &need, BREAK_WORDS, &[], 2) {
            return None;
        }
        rest = Some((limit, hit.has(2), cut.get(1)?.parse::<i64>().ok()?));
    }
    // "Shorter shifts have none" restates the limit without a number.
    if page
        .take(re!(r"(?i)\b(?:(?:all |any )?(?:shorter|other)|the other|the rest of the) shifts? (?:(?:have|has|get|gets|lose|loses|see|sees) (?:none|nothing|no (?:break|deduction)(?: taken off| removed| deducted)?)|(?:are|is) (?:paid in full|not reduced|unaffected|left alone))\b"))
        .is_some()
        && rest.is_none()
    {
        return None;
    }
    // The rule restated from the other side must be the same rule.
    if let Some(short) = short {
        let (limit, at_limit, _) = rest?;
        if short != limit || at_limit {
            return None;
        }
    }
    // The days each pay rule covers, then the rule in the same sentence.
    let mut spans: Vec<(usize, [bool; 7])> = Vec::new();
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:(?:at|on|over|during) )?(?:the |a )?weekends?(?: (?:hours|shifts|work|days|time))?(?: \(",
        weekday!(),
        r" (?:or|and) ",
        weekday!(),
        r"\))?,?"
    ))) {
        if hit.has(1) && span(&hit, 1, 2)? != [false, false, false, false, false, true, true] {
            return None;
        }
        spans.push((hit.at, [false, false, false, false, false, true, true]));
    }
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:(?:on|for|during) )?weekdays?(?: (?:hours|shifts|work|days|time))?(?: \(",
        weekday!(),
        r" (?:to|through|thru|until|-) ",
        weekday!(),
        r"\))?,?"
    ))) {
        let week = [true, true, true, true, true, false, false];
        if hit.has(1) && span(&hit, 1, 2)? != week {
            return None;
        }
        spans.push((hit.at, week));
    }
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:(?:on|from|for) )?",
        weekday!(),
        r"s? (?:to|through|thru|until|-) ",
        weekday!(),
        r"s?\b,?"
    ))) {
        spans.push((hit.at, span(&hit, 1, 2)?));
    }
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:(?:on|for) )?",
        weekday!(),
        r"s?(?: (?:or|and) ",
        weekday!(),
        r"s?)?\b,?"
    ))) {
        let mut week = [false; 7];
        for group in 1..=2 {
            if let Some(day) = hit.get(group) {
                *week.get_mut(weekday_index(day)?)? = true;
            }
        }
        spans.push((hit.at, week));
    }
    let mut plans: Vec<([bool; 7], Plan)> = Vec::new();
    let mut waived = Vec::new();
    for (at, week) in spans {
        if plans
            .iter()
            .any(|(other, _)| other.iter().zip(&week).any(|(a, b)| *a && *b))
        {
            return None;
        }
        let base = page.take_in(at, re!(concat!(
            r"(?i)\b(?:the first|up to|the initial|the opening) (\d{1,2}) (?:paid )?hours?(?: (?:of|in) (?:a|the|each|that|any) shift)? ",
            paid_at!(),
            r" ",
            rate!(),
            r"\b"
        )));
        let plan = if let Some(base) = base {
            let over = page.take_in(at, re!(concat!(
                r"(?i),? ?\b(?:and )?(?:any )?(?:paid )?hours? (?:beyond|over|past|after|above|in excess of|exceeding) (\d{1,2})(?: (?:in|of) (?:that|the same|the|a) shift)? ",
                paid_at!(),
                r" ",
                multiple!(),
                r"(?: ",
                rate!(),
                r")?\b"
            )))?;
            if base.get(1)? != over.get(1)? {
                return None;
            }
            let hours: i64 = base.get(1)?.parse().ok()?;
            Plan::Overtime(hours * 60, multiple(over.get(2)?)?)
        } else {
            let all = page.take_in(
                at,
                re!(concat!(
                    r"(?i)\b(?:every|all|each)(?: of the)? (?:paid )?hours? ",
                    paid_at!(),
                    r" (?:",
                    multiple!(),
                    r" )?",
                    rate!(),
                    r"\b"
                )),
            );
            // The same without "every hour": the pay phrase alone, with
            // nothing else in the sentence but words about paid hours.
            let all = match all {
                Some(all) => all,
                None => {
                    let all = page.take_in(
                        at,
                        re!(concat!(
                            r"(?i)\b",
                            paid_at!(),
                            r" (?:",
                            multiple!(),
                            r" )?",
                            rate!(),
                            r"\b"
                        )),
                    )?;
                    let paying = [
                        "paid", "hour", "worked", "time", "shift", "work", "day", "then", "there",
                    ];
                    let done = page
                        .find(re!(r"[A-Za-z0-9]+"))
                        .iter()
                        .all(|hit| hit.at != at);
                    if !done && !page.bag_in(at, &[], &paying, &[], 0) {
                        return None;
                    }
                    all
                }
            };
            Plan::Flat(match all.get(1) {
                Some(times) => multiple(times)?,
                None => 100,
            })
        };
        if let Some(hit) = page.take_in(at, re!(concat!(
            r"(?i),? ?\b(?:(?:and|so|with) )?the (?:",
            multiple!(),
            r"|(overtime))(?: overtime| times)? rule (?:does not apply|doesn't apply|is not used|isn't used|is not applied|does not count|is ignored|never applies|is waived|is dropped)(?: (?:on|for) (?:that|those) days?| then| there)?\b"
        ))) {
            waived.push(match hit.get(1) {
                Some(times) => Some(multiple(times)?),
                None => None,
            });
        }
        plans.push((week, plan));
    }
    // A waived rule must be the overtime rule actually stated.
    for rule in waived {
        let stated = plans.iter().any(|(_, plan)| match plan {
            Plan::Overtime(_, times) => rule.is_none_or(|w| w == *times),
            Plan::Flat(_) => false,
        });
        if !stated {
            return None;
        }
    }
    page.bag(
        &["json", "object|mapping|map|dictionary"],
        &[ASKING, REPLY_WORDS].concat(),
        &[],
        1,
    )?;
    page.settled().then_some(Rules { rest, plans, rates })
}

/// Minutes since midnight for HH:MM.
fn clock(text: &str) -> Option<i64> {
    let c = re!(r"^(\d{2}):(\d{2})$").captures(text)?;
    let (h, m): (i64, i64) = (
        c.get(1)?.as_str().parse().ok()?,
        c.get(2)?.as_str().parse().ok()?,
    );
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    if header.len() != 4 {
        return None;
    }
    let every = |at: usize, test: &dyn Fn(&str) -> bool| {
        body.iter().all(|row| row.get(at).is_some_and(|c| test(c)))
    };
    let clocks: Vec<usize> = (0..4)
        .filter(|at| every(*at, &|c| clock(c).is_some()))
        .collect();
    let days: Vec<usize> = (0..4)
        .filter(|at| every(*at, &|c| weekday_index(c).is_some()))
        .collect();
    let ([a, b], [day_at]) = (clocks.as_slice(), days.as_slice()) else {
        return None;
    };
    let who_at = (0..4).find(|at| at != a && at != b && at != day_at)?;
    // Which clock column opens a shift: by its name, else by the times.
    let role = |at: usize| {
        let name = header.get(at).map(|h| h.to_ascii_lowercase())?;
        if IN_NAMES.contains(&name.as_str()) {
            Some(true)
        } else if OUT_NAMES.contains(&name.as_str()) {
            Some(false)
        } else {
            None
        }
    };
    let a_opens = match (role(*a), role(*b)) {
        (Some(x), Some(y)) if x == y => return None,
        (Some(x), _) => x,
        (None, Some(y)) => !y,
        (None, None) => {
            let earlier = |x: usize, y: usize| {
                body.iter().all(|row| {
                    row.get(x).and_then(|c| clock(c)) < row.get(y).and_then(|c| clock(c))
                })
            };
            if earlier(*a, *b) {
                true
            } else if earlier(*b, *a) {
                false
            } else {
                return None;
            }
        }
    };
    let (in_at, out_at) = if a_opens { (*a, *b) } else { (*b, *a) };
    let r = read_rules(doc)?;
    if r.rates.is_empty() {
        return None;
    }
    // Pay accrues in cent-minutes times hundredths: 6000 units to the cent.
    let mut totals: Vec<(&str, i128)> = Vec::new();
    for cells in &body {
        let who = *cells.get(who_at)?;
        let rate = r
            .rates
            .iter()
            .find(|(n, _)| *n == who)
            .map(|(_, rate)| *rate)?;
        let day = weekday_index(cells.get(*day_at)?)?;
        let mut minutes = clock(cells.get(out_at)?)? - clock(cells.get(in_at)?)?;
        if minutes <= 0 {
            return None;
        }
        if let Some((limit, at_limit, pause)) = r.rest {
            if minutes > limit || (at_limit && minutes == limit) {
                minutes -= pause;
            }
        }
        if minutes <= 0 {
            return None;
        }
        let (_, plan) = r
            .plans
            .iter()
            .find(|(week, _)| week.get(day).copied().unwrap_or(false))?;
        let weighted = match *plan {
            Plan::Overtime(plain, times) if minutes > plain => {
                i128::from(plain) * 100 + i128::from(minutes - plain) * times
            }
            Plan::Overtime(..) => i128::from(minutes) * 100,
            Plan::Flat(times) => i128::from(minutes) * times,
        };
        let earned = weighted.checked_mul(rate)?;
        match totals.iter_mut().find(|(n, _)| *n == who) {
            Some((_, sum)) => *sum = sum.checked_add(earned)?,
            None => totals.push((who, earned)),
        }
    }
    // A listed worker with no shifts might be wanted as zero or left out.
    if totals.len() != r.rates.len() {
        return None;
    }
    let mut out = serde_json::Map::new();
    for (who, sum) in totals {
        // Fractions of a cent have no stated rounding.
        if sum % 6000 != 0 {
            return None;
        }
        out.insert(who.to_string(), cents_number(sum / 6000)?);
    }
    serde_json::to_string(&out).ok()
}
