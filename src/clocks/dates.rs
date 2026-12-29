//! Calendar questions: the n-th weekday of a month, and counting working days.

use super::calendar::{
    civil, date, day_month, day_number, iso, leap, month, month_days, weekday, weekday_of,
};
use super::common::{clauses, count, form, ordinal, plain, Form};

/// The date of "the third Sunday of September" in a year, from a stated weekday.
pub(super) fn recurring(lines: &[String]) -> Option<String> {
    let mut anchor = None;
    let mut rule = None;
    let mut asked = None;
    let mut layout = false;
    let stated_leap = |year: Option<&str>, not: bool| match year {
        Some(year) => count(year).is_some_and(|y| leap(y) != not),
        None => true,
    };
    for s in lines {
        if let Some(found) = form(s) {
            if found != Form::Date || layout {
                return None;
            }
            layout = true;
        } else if let Some(c) = re!(r"^(?:note that |recall that |remember that )?(\d{4}) is (not )?a leap year$").captures(s) {
            if !stated_leap(c.get(1).map(|m| m.as_str()), c.get(2).is_some()) {
                return None;
            }
        } else if re!(r"^use the (?:ordinary|standard|gregorian|usual|normal) calendar$").is_match(s)
        {
        } else if let Some(c) = re!(
            r"^(?:using the (?:ordinary|standard|gregorian|usual|normal) calendar(?: \((\d{4}) is (not )?a leap year\))?,? )?(?:(?:on )?(?:what|which) date|when) (?:is|will|does) the (.+?) (?:be )?(?:held|take place|fall|happen|occur|meet|celebrated|staged|run|open) in (\d{4})$"
        )
        .captures(s)
        {
            if asked.is_some() || !stated_leap(c.get(1).map(|m| m.as_str()), c.get(2).is_some()) {
                return None;
            }
            asked = Some((c.get(3)?.as_str(), count(c.get(4)?.as_str())?));
        } else if let Some(c) = re!(
            r"^(?:every year,? |each year,? )?(?:an?|the) (.+?) (?:is |are )?(?:always )?(?:held|takes place|celebrated|run|staged|meets|happens|occurs|falls|opens)(?: every year| each year| annually| yearly)? on the ([a-z]+) ([a-z]+) (?:of|in) ([a-z]+)(?: every year| each year| annually| of every year| of each year)?$"
        )
        .captures(s)
        {
            let nth = match c.get(2)?.as_str() {
                "last" => 0,
                word => ordinal(word).filter(|n| *n <= 5)?,
            };
            let subject = c.get(1)?.as_str();
            if rule.is_some() || !plain(subject, 3) {
                return None;
            }
            let (day, in_month) = (weekday(c.get(3)?.as_str())?, month(c.get(4)?.as_str())?);
            rule = Some((subject, nth, day, in_month));
        } else {
            let c = re!(r"^(.+?) (?:falls on|fell on|lands on|is|was|will be) an? ([a-z]+)$")
                .captures(s)?;
            if anchor.is_some() {
                return None;
            }
            anchor = Some((date(c.get(1)?.as_str())?, weekday(c.get(2)?.as_str())?));
        }
    }
    let ((known, known_day), (subject, nth, day, in_month)) = (anchor?, rule?);
    let (noun, year) = asked?;
    // The question must be about the event the rule describes.
    if !layout || !noun.split(' ').all(|w| subject.split(' ').any(|v| v == w)) {
        return None;
    }
    let first = day_number(year, in_month, 1)?;
    if (first - known).abs() > 150_000 {
        return None;
    }
    // Weekdays are counted on from the stated one, not looked up.
    let first_day = (known_day + first - known).rem_euclid(7);
    let length = month_days(year, in_month)?;
    let earliest = 1 + (day - first_day).rem_euclid(7);
    let on = match nth {
        0 => earliest + 7 * ((length - earliest) / 7),
        n => earliest + 7 * (n - 1),
    };
    (on <= length).then_some(())?;
    iso(day_number(year, in_month, on)?)
}

/// "(the hand-in day itself is not counted)", with or without the brackets.
fn uncounted() -> &'static regex::Regex {
    re!(
        r"^(?:(?:the (?P<stem>[a-z-]+) day|that day|the day|the day it (?:was|is) [a-z]+(?: in| off)?)(?: itself)? (?:is not counted|does not count|is excluded|is not included)|not counting (?:the (?P<stem2>[a-z-]+) day|that day|the day)(?: itself)?)$"
    )
}

/// The date of the n-th working day after a stated day, with listed closures.
pub(super) fn workdays(lines: &[String]) -> Option<String> {
    let mut open = None;
    let mut closed: Vec<(i128, i128, Option<i128>)> = Vec::new();
    let mut item = None;
    let (mut asked, mut layout) = (None, false);
    let mut stems: Vec<&str> = Vec::new();
    let closures = |list: &str| -> Option<Vec<(i128, i128, Option<i128>)>> {
        clauses(list).into_iter().map(day_month).collect()
    };
    for s in lines {
        if let Some(found) = form(s) {
            if found != Form::Date || layout {
                return None;
            }
            layout = true;
        } else if let Some(c) = re!(
            r"^(?:an?|the) (.+?) (?:works|is open|opens|operates|is staffed)(?: on| from)? ([a-z]+) (?:to|through|until|thru) ([a-z]+)(?: only| each week| every week| inclusive)?(?:,? (?:except that|except|but|and) (?:it )?(?:is )?(?:also )?(?:closed|shut) on (.+))?$"
        )
        .captures(s)
        {
            if open.is_some() || !plain(c.get(1)?.as_str(), 3) {
                return None;
            }
            let (from, to) = (weekday(c.get(2)?.as_str())?, weekday(c.get(3)?.as_str())?);
            let mut week = [false; 7];
            let mut day = from;
            for _ in 0..7 {
                *week.get_mut(usize::try_from(day).ok()?)? = true;
                if day == to {
                    break;
                }
                day = (day + 1) % 7;
            }
            open = Some(week);
            if let Some(list) = c.get(4) {
                closed.extend(closures(list.as_str())?);
            }
        } else if let Some(c) =
            re!(r"^(?:it|the [a-z]+(?: [a-z]+)?) is (?:also )?(?:closed|shut) on (.+)$").captures(s)
        {
            closed.extend(closures(c.get(1)?.as_str())?);
        } else if let Some(c) = re!(r"^(?:on )?(?:what|which) date is (?:it|the (.+?)) ([a-z]+)$").captures(s)
        {
            if asked.is_some() {
                return None;
            }
            asked = Some((c.get(1).map(|m| m.as_str()), c.get(2)?.as_str()));
        } else if let Some(c) = uncounted().captures(s) {
            stems.extend(c.name("stem").or(c.name("stem2")).map(|m| m.as_str()));
        } else {
            let c = re!(
                r"^(?:an?|the) (?P<what>.+?) (?P<handed>[a-z]+)(?: in| off)? on (?:(?P<day>[a-z]+),? )?(?P<date>.+?)(?: \(an? (?P<aside>[a-z]+)\))? is (?P<answered>[a-z]+) (?:on the (?P<nth>\S+) working day|(?P<count>\S+) working days) (?:later|after (?:the day (?:it|that it) (?:was|is) (?P<again>[a-z]+)(?: in| off)?|it (?:was|is) (?P<again2>[a-z]+)(?: in| off)?|that day|that date|that|the (?P<stem>[a-z-]+) day))(?: \((?P<note>.+)\))?$"
            )
            .captures(s)?;
            let text = |name: &str| c.name(name).map(|m| m.as_str());
            let (subject, handed, answered) = (text("what")?, text("handed")?, text("answered")?);
            let again = text("again").or(text("again2"));
            let named = plain(subject, 3) && plain(handed, 1) && plain(answered, 1);
            if item.is_some() || !named || again.is_some_and(|verb| verb != handed) {
                return None;
            }
            stems.extend(text("stem"));
            // Only the usual reading is handled: counting starts the day after.
            if let Some(note) = text("note") {
                let c = uncounted().captures(note)?;
                stems.extend(c.name("stem").or(c.name("stem2")).map(|m| m.as_str()));
            }
            let (stated, written) = match text("day") {
                Some(word) if weekday(word).is_some() => (weekday(word), text("date")?.to_string()),
                Some(word) => (None, format!("{word} {}", text("date")?)),
                None => (None, text("date")?.to_string()),
            };
            let stated = match (stated, text("aside")) {
                (None, Some(word)) => Some(weekday(word)?),
                (Some(_), Some(_)) => return None,
                (stated, None) => stated,
            };
            let start = date(&written)?;
            if stated.is_some_and(|day| day != weekday_of(start)) {
                return None;
            }
            let nth = match (text("nth"), text("count")) {
                (Some(word), _) => ordinal(word)?,
                (_, Some(word)) => count(word)?,
                _ => return None,
            };
            item = Some((subject, handed, answered, start, nth));
        }
    }
    let (week, (subject, handed, answered, start, nth)) = (open?, item?);
    // "The hand-in day" must be the day the item was handed in, not some other day.
    let stem = |word: &str| word.get(..3).map(str::to_string);
    if stems
        .iter()
        .any(|word| stem(word).is_none() || stem(word) != stem(handed))
    {
        return None;
    }
    let (noun, verb) = asked?;
    let same = noun.is_none_or(|n| n.split(' ').all(|w| subject.split(' ').any(|v| v == w)));
    if !layout || !same || verb != answered || !(1..=2000).contains(&nth) || closed.len() > 40 {
        return None;
    }
    let mut day = start;
    let mut left = nth;
    for _ in 0..20_000 {
        day += 1;
        let (year, in_month, on) = civil(day)?;
        let shut = closed
            .iter()
            .any(|(m, d, y)| *m == in_month && *d == on && y.is_none_or(|y| y == year));
        if !shut && week.get(usize::try_from(weekday_of(day)).ok()?) == Some(&true) {
            left -= 1;
            if left == 0 {
                return iso(day);
            }
        }
    }
    None
}
