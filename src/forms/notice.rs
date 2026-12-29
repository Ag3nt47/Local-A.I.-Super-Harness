//! A one-line notice template filled in for the longest-overdue record.

use super::read::{record_words, Page};
use super::vocab::notice::{FILL_WORDS, RATE_WORDS, STYLE_WORDS};
use super::words::DAY_WORDS;
use super::{calendar_agrees, plain, scaled, split_sentences, table, Date, Doc, ASKING, MONTHS};

/// How a date is written out, read off the worked example.
#[derive(Clone, Copy)]
struct Style {
    month_first: bool,
    comma: bool,
    /// Whether a one-digit day gets a leading zero, when the example shows it.
    padded: Option<bool>,
}

struct Rules<'a> {
    today: Date,
    style: Option<Style>,
    /// Cents per day for each named tier, or one rate for all when unnamed.
    rates: Vec<(Option<&'a str>, i128)>,
    tier_at: Option<usize>,
    cap: Option<i128>,
    two_decimals: bool,
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.prose.iter().flatten().any(|line| line.contains('{'))
        && doc.rows.first().is_some_and(|row| row.contains('|'))
}

/// The money phrases: a rate per day, and a ceiling on the total.
macro_rules! dollars {
    () => {
        r"\$(\d{1,6}(?:\.\d\d)?)"
    };
}

fn read_rules<'a>(
    sentences: &[&'a str],
    header: &[&'a str],
    body: &[Vec<&'a str>],
    date_at: usize,
    person_at: usize,
) -> Option<Rules<'a>> {
    // Names are the words of the person column and of one-word columns.
    let mut naming: Vec<&str> = Vec::new();
    for row in body {
        for (at, cell) in row.iter().enumerate() {
            let single = body
                .iter()
                .all(|r| r.get(at).is_some_and(|c| !c.contains(' ')));
            if at == person_at || (single && at != date_at) {
                naming.push(cell);
            }
        }
    }
    let mut page = Page::new(sentences, record_words(&naming), DAY_WORDS);
    let mut years = Vec::new();
    for row in body {
        let year = Date::iso(row.get(date_at)?)?.year;
        if !years.contains(&year) {
            years.push(year);
        }
    }
    let dated = plain(header.get(date_at)?);
    let dated = dated.strip_suffix(" date").unwrap_or(&dated).to_string();
    // How days are counted: the as-of date minus the date on the record.
    let mut days_of = Vec::new();
    if let Some(hit) = page.take(re!(r"(?i)(?:,? ?\b(?:where|with|taking|here|and|counting))? ?\b(?:the )?(?:number of )?(?:days? (?:past due|[a-z]+)|days|lateness)(?: (?:is|are) (?:counted|taken|defined|worked out|calculated|computed|found|given|measured|reckoned) (?:as|by|from)| is| are| equals?| means?|:| =| comes? from)? (?:simply |just )?(\d{4}-\d{2}-\d{2}) (?:minus|less|-) the ([a-z -]+?) date\b")) {
        if plain(hit.get(2)?) != dated {
            return None;
        }
        days_of.push(Date::iso(hit.get(1)?)?);
    }
    if !calendar_agrees(&mut page, &years) {
        return None;
    }
    // Every other date in the rules is the day the count is made on.
    for hit in page.all(re!(r"(?i)(?:\b(?:as of|as at|taking today as|taking today to be|today is|today being|today's date is|with today as|treating today as|if today is|given today is|counting from|counting up to|counted up to|counted to|up to|measured on|today,|on|until|at|is|for) |\()?(\d{4}-\d{2}-\d{2})\b\)?")) {
        days_of.push(Date::iso(hit.get(1)?)?);
    }
    let today = *days_of.first()?;
    if days_of.iter().any(|d| *d != today) {
        return None;
    }
    // Whose notice: the record that is overdue the longest.
    page.take(re!(r"(?i)\b(?:(?:has|have) been |is |are |been )?(?:past due|overdue|late|outstanding|unpaid|owing|due|out|behind|unreturned|delinquent|missing|pending|open|unsettled|kept|held)(?: for| by)? the (?:longest|most|greatest number of|largest number of)(?: time| days| period| while)?\b"))
        .or_else(|| page.take(re!(r"(?i)\b(?:is |are )?(?:the )?(?:longest|most|furthest|farthest)[- ](?:overdue|late|outstanding|behind)\b")))
        .or_else(|| page.take(re!(r"(?i)\b(?:is |are )?(?:the )?(?:furthest|farthest|longest|most)(?: days)? (?:past|beyond|behind|over) (?:its|the|their|his|her) [a-z -]+? date\b")))
        .or_else(|| page.take(re!(r"(?i)\b(?:with |having |has )?the (?:earliest|oldest) [a-z -]+? date\b")))
        .or_else(|| page.take(re!(r"(?i)\b(?:overdue|late) by the (?:most|greatest number of|largest number of) days\b")))
        .or_else(|| page.take(re!(r"(?i)\b(?:is |are )?the (?:most|greatest number of|largest number of) days (?:overdue|late|outstanding|past due|behind|unpaid|owing)\b")))?;
    // The template is to be filled in and returned alone.
    page.bag(&["template"], &[FILL_WORDS, ASKING].concat(), &[], 1)?;
    // The written form of the date, shown by an example.
    let shown = page
        .take(re!(concat!(r"\b(\d{1,2}) ", month!(), r"()(),? \d{4}\b")))
        .or_else(|| page.take(re!(concat!(r"\b()()", month!(), r" (\d{1,2})(,?) \d{4}\b"))));
    let style = match shown {
        Some(hit) => {
            let month_first = hit.get(1).is_none_or(str::is_empty);
            let day = if month_first {
                hit.get(4)?
            } else {
                hit.get(1)?
            };
            let padded = match day.as_bytes() {
                [_] => Some(false),
                [b'0', _] => Some(true),
                _ => None,
            };
            // The parts named in words must come in the order shown.
            let whole = page.text(hit.at).to_ascii_lowercase();
            let said = format!("{} {}", whole.get(..hit.start())?, whole.get(hit.end()..)?);
            let said = said.as_str();
            let spot = |word: &str| {
                re!(r"[a-z]+")
                    .find_iter(said)
                    .position(|m| m.as_str() == word)
            };
            if let (Some(day), Some(month)) = (spot("day"), spot("month")) {
                if (month < day) != month_first {
                    return None;
                }
            }
            if spot("year").is_some_and(|y| spot("month").is_some_and(|m| y < m)) {
                return None;
            }
            // A part said to come first or last must stand there; the year
            // always ends the forms read here.
            for placed in re!(r"\b(day|month|year)(?: name| number| part)?(?: comes| goes| is| written| placed| put)? (first|last)\b").captures_iter(said) {
                let part = placed.get(1).map_or("", |m| m.as_str());
                let first = placed.get(2).is_some_and(|m| m.as_str() == "first");
                let fits = match (part, first) {
                    ("month", true) => month_first,
                    ("day", true) => !month_first,
                    ("year", false) => true,
                    _ => false,
                };
                if !fits {
                    return None;
                }
            }
            let more: Vec<&str> = dated.split(' ').collect();
            let style_words = [STYLE_WORDS, ASKING].concat();
            if !page.bag_in(hit.at, &["date"], &style_words, &more, 2) {
                return None;
            }
            Some(Style {
                month_first,
                comma: hit.get(5).is_some_and(|c| c == ","),
                padded,
            })
        }
        None => None,
    };
    // The charge: a rate per day, by tier when tiers are named, and a cap.
    let rate_hits = page.all(re!(concat!(
        r"(?i)",
        dollars!(),
        r" (?:per|for each|for every|a|each|every)(?: (?:overdue|late|extra|additional|calendar|full))? day(?: (?:late|overdue|past due|unpaid|owing|outstanding|behind))?\b"
    )));
    let cap = match page.take(re!(concat!(
        r"(?i),? ?\b(?:and )?(?:is )?(?:capped at|a cap of|cap of|up to a maximum of|to a maximum of|a maximum of|maximum of|at most|stops (?:growing|rising|increasing|climbing) at|stops at|never (?:exceeds|goes above|goes over|rises above)|never more than|no more than|not more than|but not above|with a ceiling of|a ceiling of|with a limit of|a limit of|cannot exceed|can't exceed|limited to|tops out at|maxes out at|a ceiling of|no more than|will not exceed|not exceeding) ",
        dollars!(),
        r"\b"
    ))) {
        Some(hit) => Some(scaled(hit.get(1)?, 2)?),
        None => None,
    };
    let mut rates: Vec<(Option<&'a str>, i128)> = Vec::new();
    let mut tier_at = None;
    if let [only] = rate_hits.as_slice() {
        rates.push((None, scaled(only.get(1)?, 2)?));
    } else {
        // The tier column is the one whose values each sit beside a rate.
        let spots: Vec<(usize, usize)> = rate_hits.iter().map(|h| (h.at, h.start())).collect();
        for at in (0..header.len()).filter(|at| *at != date_at && *at != person_at) {
            let mut values: Vec<&str> = Vec::new();
            for row in body {
                let cell = *row.get(at)?;
                if !values.contains(&cell) {
                    values.push(cell);
                }
            }
            let text_has = |value: &str| sentences.iter().any(|s| s.contains(value));
            if values.len() > rate_hits.len() || !values.iter().all(|v| text_has(v)) {
                continue;
            }
            // Tiers the rules name but no record uses still need a place.
            let mut tiers: Vec<((usize, usize), &'a str)> = Vec::new();
            for value in values {
                let places = page.take_literal(value);
                let [place] = places.as_slice() else {
                    return None;
                };
                tiers.push((*place, value));
            }
            if tier_at.replace(at).is_some() || tiers.len() != spots.len() {
                return None;
            }
            tiers.sort();
            let tier_first = tiers.first()?.0 < *spots.first()?;
            for (i, ((place, value), hit)) in tiers.iter().zip(&rate_hits).enumerate() {
                let spot = (hit.at, hit.start());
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
                rates.push((Some(*value), scaled(hit.get(1)?, 2)?));
            }
        }
        tier_at?;
    }
    let two_decimals = page
        .take(re!(r"(?i),? ?\b(?:(?:and|always|is|are|be) )*(?:(?:shown|written|displayed|given|printed|formatted|quoted|stated|expressed)(?: out)? )?(?:with|to|using|in|have|has|having|carry|carries|carrying|show|shows|showing|keep|keeps) (?:exactly )?(?:two|2) (?:decimals|decimal places|decimal digits|digits after the point|digits after the decimal point|places after the point|places after the decimal point)\b"))
        .is_some();
    // What is left around the rates is the charge's name and its tiers.
    let mut rate_places: Vec<usize> = rate_hits.iter().map(|hit| hit.at).collect();
    rate_places.dedup();
    for at in rate_places {
        page.bag_in(at, &[], RATE_WORDS, &[], 2);
    }
    page.settled().then_some(Rules {
        today,
        style,
        rates,
        tier_at,
        cap,
        two_decimals,
    })
}

fn write_date(date: Date, style: Style) -> Option<String> {
    let month = MONTHS.get(usize::try_from(date.month - 1).ok()?)?;
    let day = match (date.day < 10, style.padded) {
        (true, Some(true)) => format!("0{}", date.day),
        (true, None) => return None,
        _ => date.day.to_string(),
    };
    let comma = if style.comma { "," } else { "" };
    Some(if style.month_first {
        format!("{month} {day}{comma} {}", date.year)
    } else {
        format!("{day} {month} {}", date.year)
    })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    // The template is the one rule paragraph with fields in braces.
    let mut template = None;
    let mut sentences = Vec::new();
    for block in &doc.prose {
        if block.iter().any(|line| line.contains('{')) {
            let [line] = block.as_slice() else {
                return None;
            };
            if template.replace(*line).is_some() {
                return None;
            }
        } else {
            for line in block {
                split_sentences(line, &mut sentences);
            }
        }
    }
    let template = template?;
    let (header, body) = table(&doc.rows)?;
    let is_date = |at: usize| {
        body.iter()
            .all(|row| row.get(at).is_some_and(|c| Date::iso(c).is_some()))
    };
    let date_at = (0..header.len()).find(|at| is_date(*at))?;
    if (0..header.len()).filter(|at| is_date(*at)).count() != 1 {
        return None;
    }
    // The person is the column the task names its reader by.
    let task = sentences.first()?.to_ascii_lowercase();
    let named = re!(r"\b(?:whichever|the|whatever|that|which) ([a-z]+)\b")
        .captures_iter(&task)
        .filter_map(|c| c.get(1))
        .find_map(|m| {
            (0..header.len()).find(|at| {
                header
                    .get(*at)
                    .is_some_and(|h| h.eq_ignore_ascii_case(m.as_str()))
            })
        });
    let person_at = named.filter(|at| *at != date_at)?;
    let r = read_rules(&sentences, &header, &body, date_at, person_at)?;
    // Longest overdue is the earliest date; a shared lead has no answer.
    let mut best: Option<(i64, Date, &Vec<&str>)> = None;
    let mut tied = false;
    for cells in &body {
        let due = Date::iso(cells.get(date_at)?)?;
        let days = r.today.number() - due.number();
        // Every record's tier must have a rate, not only the one chosen.
        if let Some(at) = r.tier_at {
            let tier = *cells.get(at)?;
            r.rates.iter().find(|(t, _)| *t == Some(tier))?;
        }
        match &best {
            Some((most, ..)) if days < *most => {}
            Some((most, ..)) if days == *most => tied = true,
            _ => {
                tied = false;
                best = Some((days, due, cells));
            }
        }
    }
    let (days, due, cells) = best?;
    if tied || days <= 0 {
        return None;
    }
    let rate = match r.tier_at {
        Some(at) => {
            let tier = *cells.get(at)?;
            r.rates.iter().find(|(t, _)| *t == Some(tier))?.1
        }
        None => r.rates.first()?.1,
    };
    let mut fine = rate.checked_mul(i128::from(days))?;
    if let Some(cap) = r.cap {
        fine = fine.min(cap);
    }
    let name: Vec<&str> = cells.get(person_at)?.split_whitespace().collect();
    let dated = plain(header.get(date_at)?);
    let dated = dated.strip_suffix(" date").unwrap_or(&dated).to_string();
    let mut out = String::new();
    let mut rest = template;
    let mut filled = 0;
    while let Some((before, after)) = rest.split_once('{') {
        let (key, after) = after.split_once('}')?;
        if before.contains('}') || key.contains('{') {
            return None;
        }
        out.push_str(before);
        let key = plain(key);
        let priced = before.ends_with('$');
        let column = (0..header.len()).find(|at| header.get(*at).is_some_and(|h| plain(h) == key));
        match key.as_str() {
            _ if priced => {
                let money = [
                    "fine",
                    "surcharge",
                    "interest",
                    "levy",
                    "charge",
                    "fee",
                    "penalty",
                    "amount",
                    "total",
                    "late charge",
                    "late fee",
                    "cost",
                    "sum",
                ];
                if !money.contains(&key.as_str()) || !r.two_decimals {
                    return None;
                }
                out.push_str(&format!("{}.{:02}", fine / 100, fine % 100));
            }
            "first name" | "given name" | "forename" | "last name" | "surname" | "family name" => {
                // One word could be either part of a name.
                if name.len() < 2 {
                    return None;
                }
                let part = if matches!(key.as_str(), "first name" | "given name" | "forename") {
                    name.first()
                } else {
                    name.last()
                };
                out.push_str(part?);
            }
            "days" | "days overdue" | "days late" | "number of days" | "day count" => {
                out.push_str(&days.to_string());
            }
            _ if key == "date" || key.strip_suffix(" date").unwrap_or(&key) == dated => {
                out.push_str(&write_date(due, r.style?)?);
            }
            "name" | "full name" if column.is_none() => out.push_str(&name.join(" ")),
            _ => {
                let at = column.filter(|at| *at != date_at)?;
                out.push_str(cells.get(at)?);
            }
        }
        filled += 1;
        rest = after;
    }
    if rest.contains('}') || filled == 0 {
        return None;
    }
    out.push_str(rest);
    Some(out)
}
