//! Working days in inclusive date ranges, less stated holidays.

use super::read::{record_words, Page};
use super::{calendar_agrees, count, table, weekday_index, Date, Doc, ASKING};

/// A range longer than this is not a job on a small schedule.
const MAX_SPAN: i64 = 3700;

const START_NAMES: &[&str] = &[
    "start",
    "starts",
    "first",
    "from",
    "begin",
    "begins",
    "beginning",
    "open",
    "opens",
    "out",
    "pickup",
    "arrival",
    "arrive",
    "checkin",
    "in",
];
const END_NAMES: &[&str] = &[
    "end",
    "ends",
    "last",
    "to",
    "finish",
    "until",
    "through",
    "close",
    "closes",
    "back",
    "return",
    "departure",
    "depart",
    "checkout",
    "due",
];

const COUNT_WORDS: &[&str] = &[
    "count",
    "work",
    "how",
    "many",
    "number",
    "contains",
    "contain",
    "find",
    "determine",
    "compute",
    "calculate",
    "tally",
    "total",
    "fall",
    "falls",
    "lie",
    "inside",
    "covers",
    "cover",
    "period",
    "range",
    "span",
    "day",
];

/// Words that change which days a range covers or which days count.
const RANGE_WORDS: &[&str] = &[
    "weekday",
    "weekdays",
    "weekend",
    "weekends",
    "holiday",
    "holidays",
    "today",
    "tomorrow",
    "yesterday",
    "before",
    "prior",
    "preceding",
];

const HOLIDAY_WORDS: &[&str] = &[
    "site", "public", "bank", "national", "local", "depot", "office", "shop", "yard", "company",
    "day", "date", "observed", "these", "those", "listed", "namely", "fall", "falls",
];

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.get(1).is_some_and(|row| {
        row.len() >= 21 && re!(r"\d{4}-\d{2}-\d{2}\s*[,;|\t]\s*\d{4}-\d{2}-\d{2}").is_match(row)
    })
}

struct Rules {
    /// Whether each weekday, Monday first, is worked.
    week: [bool; 7],
    holidays: Vec<Date>,
    /// The start and end column names as the rules give them.
    ends: Option<(String, String)>,
}

fn head_name(cell: &str) -> String {
    let lower = cell.to_ascii_lowercase();
    lower
        .strip_suffix(" date")
        .or(lower.strip_suffix("_date"))
        .unwrap_or(&lower)
        .to_string()
}

/// Whether the text has the stem in its "-ies" plural.
fn hit_ies(text: &str, stem: &str) -> bool {
    text.to_ascii_lowercase().contains(&format!("{stem}ies"))
}

fn read_rules(doc: &Doc, header: &[&str], years: &[i64]) -> Option<Rules> {
    let sentences = doc.sentences();
    let rows = doc.rows.get(1..)?;
    let mut page = Page::new(&sentences, record_words(rows), RANGE_WORDS);
    // Stated weekdays and month lengths must agree with the calendar.
    if !calendar_agrees(&mut page, years) {
        return None;
    }
    // Both ends of a range count.
    let both = page
        .take(re!(r"(?i),? ?\b(?:with |and |counting |including )?both(?: of)?(?: those| these| the)?(?: dates| days| ends| endpoints| end dates)? (?:are |being |is )?(?:included|inclusive|counted|count|counting)\b"))
        .or_else(|| page.take(re!(r"(?i),? ?\b(?:and )?(?:including|counting|count|counts|include|includes|covering|covers|taking in|takes in) both(?: dates| ends| days| of them| endpoints)?\b")))
        .or_else(|| page.take(re!(r"(?i),? ?\b(?:the )?(?:first|start) and (?:the )?(?:last|end)(?: dates?| days?)? (?:both )?(?:count|included|are counted|are included|inclusive)\b")))
        .or_else(|| page.take(re!(r"(?i),? ?\binclusive(?: of both(?: dates| ends)?)?\b")));
    // A range that says "up to and including" has said the same.
    let span = page.take(re!(r"(?i)\bfrom (?:its|the|their|a) ([a-z]+)(?: date| day)? (?:through|to|until|up to|till|thru)( and including)? (?:its|the|their|a) ([a-z]+)(?: date| day)?\b"));
    if both.is_none() && !span.as_ref().is_some_and(|hit| hit.has(2)) {
        return None;
    }
    // A range from a date to the same date is not what a record holds.
    if span.as_ref().is_some_and(|hit| {
        hit.get(1)
            .zip(hit.get(3))
            .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
    }) {
        return None;
    }
    let ends = span.and_then(|hit| {
        Some((
            hit.get(1)?.to_ascii_lowercase(),
            hit.get(3)?.to_ascii_lowercase(),
        ))
    });
    // Which weekdays are worked, and what such a day is called.
    let mut week = [false; 7];
    let mut done: Option<String> = None;
    let (place, kind) = if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b(?:(?:an?|the) )?([a-z]+) days? (?:is|are|means?|being|covers?|runs?|counts? as) (?:(?:any|every|each|all|the|those) )?(?:days? )?(?:from |of |that fall on |falling on |between )?",
        weekday!(),
        r"s? (?:to|through|thru|until|-) ",
        weekday!(),
        r"s?(?: inclusive)?(?: only| alone| and no other days?)?\b"
    ))) {
        let (from, to) = (weekday_index(hit.get(2)?)?, weekday_index(hit.get(3)?)?);
        let mut day = from;
        loop {
            *week.get_mut(day)? = true;
            if day == to {
                break;
            }
            day = (day + 1) % 7;
        }
        (hit.at, hit.get(1)?)
    } else if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b(?:only )?",
        weekday!(),
        r"s? (?:to|through|thru|until|-) ",
        weekday!(),
        r"s? (?:count|counts|are counted|qualify|are)(?: as)? ([a-z]+) days?\b"
    ))) {
        let (from, to) = (weekday_index(hit.get(1)?)?, weekday_index(hit.get(2)?)?);
        let mut day = from;
        loop {
            *week.get_mut(day)? = true;
            if day == to {
                break;
            }
            day = (day + 1) % 7;
        }
        (hit.at, hit.get(3)?)
    } else if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b([a-z]+?)(?:ies|s)? (?:happen|happens|run|runs|are made|is made|take place|takes place|are scheduled|operate|operates|go out|are held|is held|are worked|is worked)(?: only)?(?: on| from| every)? ",
        weekday!(),
        r"s? (?:to|through|thru|until|-) ",
        weekday!(),
        r"s?(?: inclusive)?(?: only)?\b"
    ))) {
        // The days are named by what is done on them.
        let (from, to) = (weekday_index(hit.get(2)?)?, weekday_index(hit.get(3)?)?);
        let mut day = from;
        loop {
            *week.get_mut(day)? = true;
            if day == to {
                break;
            }
            day = (day + 1) % 7;
        }
        done = Some(hit.get(1)?.to_ascii_lowercase());
        (hit.at, hit.get(1)?)
    } else {
        let hit = page.take(re!(
            r"(?i)\b(?:(?:an?|the) )?([a-z]+) days? (?:is|are|means?) (?:(?:any|every|all|each) )?weekdays?\b"
        ))?;
        week = [true, true, true, true, true, false, false];
        (hit.at, hit.get(1)?)
    };
    // "Deliveries" are counted in "delivery days".
    let kind = match &done {
        Some(stem) if hit_ies(page.text(place), stem) => format!("{stem}y"),
        _ => kind.to_ascii_lowercase(),
    };
    // Holidays: dates named as exceptions to the rule, wherever they sit.
    let mut holidays = Vec::new();
    let excepted = page
        .take_in(place, re!(r"(?i),? ?\b(?:that is not|which is not|that isn't|that are not|which are not|except(?: for)?|excluding|apart from|other than|but not|not counting|not including|leaving out|omitting|skipping|unless it is|aside from|save for)\b"))
        .is_some();
    let mut stated = None;
    let mut echoed: Vec<i64> = Vec::new();
    let mut dated: Vec<usize> = Vec::new();
    for hit in page.all(re!(r"\b\d{4}-\d{2}-\d{2}\b")) {
        let day = Date::iso(hit.get(0)?)?;
        if holidays.contains(&day) {
            return None;
        }
        holidays.push(day);
        if !dated.contains(&hit.at) {
            dated.push(hit.at);
        }
    }
    for at in dated {
        // What follows from a day off may be spelled out.
        let follows = page.take_in(at, re!(concat!(r"(?i),? ?\b(?:(?:and|so|hence|therefore|which means|meaning) )*(?:that )?(?:it|that day|they|those days|those|these|both|neither|(?:those|these|the) ", num!(), r" (?:days|dates)) (?:is|are|does|do|counts?) not (?:one|count|counted|among them|[a-z]+ days?|an? [a-z]+ day)\b")));
        // "No deliveries are made on ..." names days off by what is not done.
        let none_done = match &done {
            Some(stem) => page
                .take_in(at, re!(r"(?i)^(?:(?:but|and|also|however),? )?(?:there (?:is|are) )?no ([a-z]+) (?:(?:is|are|will be|can be) )?(?:(?:made|held|scheduled|run|worked|possible|done|take place|takes place|happen|happens) )?on\b"))
                .is_some_and(|hit| {
                    hit.get(1)
                        .is_some_and(|word| word.to_ascii_lowercase().starts_with(stem.as_str()))
                }),
            None => false,
        };
        // A count repeated there must be the number of dates given.
        if let Some(said) = follows.as_ref().and_then(|hit| hit.get(1)) {
            echoed.push(count(said)?);
        }
        // Said without the denial, the clause would count the day instead.
        if follows.is_none()
            && re!(r"(?i)\b(?:so|hence|therefore|which means|meaning|thus)(?: that)? (?:it|that day|they|those days|those|these|both)(?: [a-z]+)? (?:is|are|counts?|does|do)(?: count)?(?: as)? (?:one|ones|counted|among them|an? [a-z]+ day|[a-z]+ days)\b").is_match(page.text(at))
        {
            return None;
        }
        if let Some(hit) = page.take_in(
            at,
            re!(concat!(
                r"(?i)\b(?:one of )?(?:the )?",
                num!(),
                r" (?:[a-z]+ ){0,2}?(?:holidays?|days|dates|closures?)\b"
            )),
        ) {
            if stated.replace(count(hit.get(1)?)?).is_some() {
                return None;
            }
        }
        let called = page
            .take_in(at, re!(r"(?i)\b(?:is |are |was |being )?(?:the|an?) (?:[a-z]+ )?(?:holiday|closure|closed day)\b"))
            .is_some();
        if called && stated.replace(1).is_some() {
            return None;
        }
        // Unless denied, the kind of day being counted has no place there.
        if at != place {
            let times = |text: &str| text.to_ascii_lowercase().matches(kind.as_str()).count();
            let denied = follows.as_ref().and_then(|hit| hit.get(0)).map_or(0, times);
            if times(page.text(at)) > denied {
                return None;
            }
        }
        // Away from the rule itself, the sentence must call them days off.
        if at != place || !excepted {
            let need: &[&str] = if called || none_done {
                &[]
            } else {
                &["holiday|closed|shut|closure"]
            };
            let left = page
                .find(re!(r"[A-Za-z0-9]+"))
                .iter()
                .any(|hit| hit.at == at);
            if (left || !need.is_empty()) && !page.bag_in(at, need, HOLIDAY_WORDS, &[&kind], 2) {
                return None;
            }
        }
    }
    let listed = i64::try_from(holidays.len()).ok();
    if echoed.iter().any(|n| Some(*n) != listed) {
        return None;
    }
    if stated.is_some_and(|n| i64::try_from(holidays.len()).ok() != Some(n))
        || (excepted && holidays.is_empty())
    {
        return None;
    }
    // The reply and the task.
    let nouns: Vec<String> = header.iter().map(|h| h.to_ascii_lowercase()).collect();
    let mut more: Vec<&str> = nouns.iter().map(String::as_str).collect();
    more.push(&kind);
    let asked = [
        "count",
        "code",
        "id",
        "identifier",
        "day",
        "label",
        "reference",
    ];
    page.bag(
        &["json", "object|mapping|map|dictionary"],
        &[ASKING, &asked[..]].concat(),
        &more,
        1,
    )?;
    page.bag(&[&kind, "day"], COUNT_WORDS, &more, 3);
    page.settled().then_some(Rules {
        week,
        holidays,
        ends,
    })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    if header.len() != 3 {
        return None;
    }
    let is_date = |at: usize| {
        body.iter()
            .all(|row| row.get(at).is_some_and(|c| Date::iso(c).is_some()))
    };
    let dates: Vec<usize> = (0..3).filter(|at| is_date(*at)).collect();
    let [a, b] = dates.as_slice() else {
        return None;
    };
    let code_at = (0..3).find(|at| at != a && at != b)?;
    let mut years: Vec<i64> = Vec::new();
    for row in &body {
        for at in [*a, *b] {
            let year = Date::iso(row.get(at)?)?.year;
            if !years.contains(&year) {
                years.push(year);
            }
        }
    }
    let r = read_rules(doc, &header, &years)?;
    // Which date column starts a range: by its name, by the names the
    // rules use, or failing both by the dates themselves.
    let (name_a, name_b) = (head_name(header.get(*a)?), head_name(header.get(*b)?));
    let role = |name: &str| {
        if START_NAMES.contains(&name) {
            Some(true)
        } else if END_NAMES.contains(&name) {
            Some(false)
        } else {
            r.ends.as_ref().and_then(|(start, end)| {
                (name == start)
                    .then_some(true)
                    .or((name == end).then_some(false))
            })
        }
    };
    let a_starts = match (role(&name_a), role(&name_b)) {
        (Some(x), Some(y)) if x == y => return None,
        (Some(x), _) => x,
        (None, Some(y)) => !y,
        (None, None) => {
            let pairs: Vec<(Date, Date)> = body
                .iter()
                .filter_map(|row| Some((Date::iso(row.get(*a)?)?, Date::iso(row.get(*b)?)?)))
                .collect();
            if pairs.iter().all(|(x, y)| x <= y) {
                true
            } else if pairs.iter().all(|(x, y)| y <= x) {
                false
            } else {
                return None;
            }
        }
    };
    let (start_at, end_at) = if a_starts { (*a, *b) } else { (*b, *a) };
    let holidays: Vec<i64> = r.holidays.iter().map(|d| d.number()).collect();
    let mut out = serde_json::Map::new();
    for cells in &body {
        let code = *cells.get(code_at)?;
        let start = Date::iso(cells.get(start_at)?)?;
        let end = Date::iso(cells.get(end_at)?)?.number();
        let begin = start.number();
        if out.contains_key(code) || end < begin || end - begin > MAX_SPAN {
            return None;
        }
        let mut weekday = start.weekday();
        let mut days = 0_i64;
        for day in begin..=end {
            if r.week.get(weekday).copied()? && !holidays.contains(&day) {
                days += 1;
            }
            weekday = (weekday + 1) % 7;
        }
        out.insert(code.to_string(), serde_json::Value::from(days));
    }
    serde_json::to_string(&out).ok()
}
