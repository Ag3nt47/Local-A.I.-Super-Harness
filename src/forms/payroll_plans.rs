//! What the paid hours of each day earn: which days a rule speaks of, the
//! hour later hours start at and the multiple of the rate.

use super::payroll::Plan;
use super::payroll_rest::hours_worth;
use super::read::Page;
use super::roles::day_groups;
use super::{scaled, Doc};

#[rustfmt::skip]
const PLAN_NOISE: &[&str] = &[
    "different", "remunerated", "payable", "hour", "hours", "hourly", "rate", "rates", "time",
    "each", "every", "all", "any", "both", "shift", "shifts", "per", "day", "days", "weekend",
    "weekends", "weekday", "weekdays", "holiday", "overtime", "rule", "rules", "same", "first",
    "further", "additional", "over", "after", "then", "more", "beyond", "within", "above",
    "that", "instead", "but", "however", "whole", "one", "counts", "count", "initial", "longer",
    "excess", "extra", "times", "other", "others", "applies", "single", "up",
];

/// The plain rate: a word for "usual" before the rate, or whose it is.
macro_rules! plain_rate {
    () => {
        r"(?i)\b(?:normal|normally|usual|standard|base|basic|regular|ordinary|plain|flat|hourly|single|own|straight|person's|worker's|employee's)(?: [a-z]+)? (?:rates?|pay|wage)\b|\b(?:the|that|their|his|her) (?:hourly )?rate\b|\bat (?:base|normal|standard|basic|plain) rate\b|\bstraight time\b"
    };
}

/// A count of hours in digits or words, or the ordinal of an hour.
macro_rules! hours {
    () => {
        r"(\d{1,2}(?:\.\d{1,2})?|(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)(?: and a half)?|fourth|fifth|sixth|seventh|eighth|ninth|tenth|eleventh|twelfth)(?: and a half)?"
    };
}

/// One part of a day's rule: the first hours, or those after them.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    First,
    Later,
}

/// A pay multiple in hundredths of the plain rate.
fn multiples(text: &str) -> Option<Vec<(i128, usize, usize)>> {
    let mut out = Vec::new();
    for c in re!(r"(?i)\b(?:(\d(?:\.\d{1,2})?) ?(?:times|x)\b|(?:at |x ?)(\d\.\d{1,2})\b|(one and a half times|time[- ]and[- ]a[- ]half|half as much again)\b|(one and a quarter times|time[- ]and[- ]a[- ]quarter)\b|(double[- ]time|doubled?|twice|two times)\b|(two and a half times)\b|(tripled?|treble|three times)\b|(\d{3}) ?(?:%|per ?cent))").captures_iter(text) {
        let whole = c.get(0)?;
        let value = if let Some(m) = c.get(1).or(c.get(2)) {
            scaled(m.as_str(), 2)?
        } else if let Some(m) = c.get(8) {
            m.as_str().parse().ok()?
        } else {
            [(3, 150), (4, 125), (5, 200), (6, 250), (7, 300)]
                .iter()
                .find(|(group, _)| c.get(*group).is_some())?
                .1
        };
        if !(100..=1000).contains(&value) {
            return None;
        }
        out.push((value, whole.start(), whole.end()));
    }
    Some(out)
}

/// What the hours of one kind of day earn, from the text about it.
/// `None` in the outer option when the text cannot be followed; the
/// second value says whether later hours are priced.
fn plan(
    page: &mut Page,
    places: &[(usize, usize, usize)],
    waived: &mut Vec<(usize, usize, usize)>,
) -> Option<Plan> {
    let mut groups: Vec<(Option<Part>, Option<i128>)> = Vec::new();
    let mut threshold: Option<i64> = None;
    let mut plain = false;
    let mut waiver = false;
    let mut per_shift = false;
    let mut later_rule = false;
    for &(at, lo, hi) in places {
        let text = page.text(at).get(lo..hi)?;
        per_shift |= re!(r"(?i)\b(?:shifts?|day|daily)\b").is_match(text);
        if re!(r"(?i)\b(?:week|weekly|fortnight|month)\b").is_match(
            &re!(r"(?i)\bof the week\b|\bduring the week\b|\bthe rest of the week\b")
                .replace_all(text, ""),
        ) {
            return None;
        }
        let times = multiples(text)?;
        let mut start = 0;
        let mut cuts: Vec<(usize, usize)> =
            re!(r"(?i),? (?:and|while|whereas|but|with|so)(?: then)? |, |: |\. | - ")
                .find_iter(text)
                .map(|m| (m.start(), m.end()))
                .filter(|(from, to)| !times.iter().any(|(_, s, e)| s < to && from < e))
                .filter(|(from, _)| {
                    !re!(r"(?i)\b(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven)$")
                        .is_match(text.get(..*from).unwrap_or(""))
                        || !text.get(*from..).unwrap_or("").starts_with(" and a half")
                })
                .filter(|(from, _)| {
                    !text
                        .get(*from..)
                        .unwrap_or("")
                        .starts_with(" and including")
                })
                .collect();
        cuts.push((text.len(), text.len()));
        for (end, next) in cuts {
            let clause = text.get(start..end)?;
            let from = start;
            start = next;
            // The rule for later hours set aside for these days.
            if re!(r"(?i)\b(?:no|without)(?: \w+)? (?:1\.5x?|overtime|time[- ]and[- ]a[- ]half)\b|\b(?:overtime|rules?|1\.5|\d\.\d{1,2}|time-and-a-half|threshold|distinction|split|limit)\b.*(?:\bnot\b|n't\b|\bnever\b|\bignored\b|\bwaived\b|\bdropped\b|\bno longer\b|\bset aside\b)").is_match(clause)
                || re!(r"(?i)^(?:however long|whatever|regardless of|no matter|irrespective of|even (?:if|when|beyond|past)) .*\b(?:shift|long|length|hours?|day)\b").is_match(clause)
            {
                // "... does not apply unless it is late" sets less aside.
                if re!(r"(?i)\b(?:unless|except|excluding|until|if|when|only|twice|half price|other)\b").is_match(clause)
                    && !re!(r"(?i)^even (?:if|when)\b").is_match(clause)
                {
                    return None;
                }
                waiver = true;
                waived.push((at, lo + from, lo + end));
                continue;
            }
            later_rule |= re!(r"(?i)\b(?:overtime|time[- ]and[- ]a[- ]half)\b").is_match(clause);
            // "On all days except Sunday" was read as the days it leaves.
            let bare = re!(r"(?i)\b(?:on )?(?:every|any|all|each)(?: other)? days?(?: of the week)?,? except(?: for)?(?: on)? [A-Z][a-z]+days?\b").replace(clause, "");
            if re!(r"(?i)\b(?:not|no|never|unless|except|if|only|when)\b|n't\b").is_match(&bare) {
                return None;
            }
            let first: Vec<_> = re!(concat!(
                r"(?i)\b(?:first|initial|opening|up to|until|within|no more than|at most)(?: and including)?(?: the)?(?: first)?(?: paid)? ",
                hours!(),
                r"\b"
            )).captures_iter(clause).collect();
            let later: Vec<_> = re!(concat!(
                r"(?i)\b(?:beyond|over|above|after|past|exceeding|in excess of|more than|on top of)(?: the)?(?: first)?(?: paid)? ",
                hours!(),
                r"\b"
            )).captures_iter(clause).collect();
            // A shift longer than some length is a condition, not an hour.
            if re!(r"(?i)\b(?:shifts?|days?|anyone|works?|lasts?|lasting|running|runs|longer)\b(?: that| which| is| are| of| for)* (?:over|above|beyond|past|exceeding|in excess of|more than|longer than|than)\b").is_match(clause) {
                return None;
            }
            // "The hours after the first 8" holds "the first 8" as well.
            let first: Vec<_> = first
                .into_iter()
                .filter(|f| {
                    let inner = f.get(0).map(|m| (m.start(), m.end()));
                    !later.iter().filter_map(|l| l.get(0)).any(|l| {
                        inner.is_some_and(|(start, end)| l.start() < start && end <= l.end())
                    })
                })
                .collect();
            let rest = re!(r"(?i)\b(?:beyond|over|above|after|past) (?:that|this|those|it)\b|\b(?:the |any |all )?(?:rest|remainder)\b|\b(?:remaining|further|additional|extra|later|subsequent|other) (?:paid )?(?:hours?|time|minutes)\b|\b(?:anything|everything|any|all) (?:beyond|over|above|more|else|longer|further)\b(?: (?:that|this))?").find_iter(clause).next();
            let part = match (first.as_slice(), later.as_slice(), rest) {
                ([], [], None) => None,
                ([one], [], None) => Some((Part::First, one.get(1))),
                ([], [one], _) => Some((Part::Later, one.get(1))),
                ([], [], Some(_)) => Some((Part::Later, None)),
                _ => return None,
            };
            if let Some((_, Some(said))) = part {
                let hours = hours_worth(said.as_str())?;
                if threshold.is_some_and(|known| known != hours) {
                    return None;
                }
                threshold = Some(hours);
            }
            let inside: Vec<i128> = times
                .iter()
                .filter(|(_, s, e)| from <= *s && *e <= end)
                .map(|(v, _, _)| *v)
                .collect();
            let much = match inside.as_slice() {
                [] => None,
                [one] => Some(*one),
                _ => return None,
            };
            plain |= much.is_none() && re!(plain_rate!()).is_match(clause);
            for m in first.iter().chain(&later).filter_map(|c| c.get(0)) {
                page.mark(at, lo + from + m.start(), lo + from + m.end());
            }
            if let Some(m) = rest {
                page.mark(at, lo + from + m.start(), lo + from + m.end());
            }
            match (part.map(|(p, _)| p), much) {
                (None, None) => {}
                (Some(part), None) => match groups.last_mut() {
                    Some((slot @ None, Some(_))) => *slot = Some(part),
                    _ => groups.push((Some(part), None)),
                },
                (None, Some(much)) => match groups.last_mut() {
                    Some((Some(Part::Later), slot @ None)) => *slot = Some(much),
                    _ => groups.push((None, Some(much))),
                },
                (Some(part), Some(much)) => groups.push((Some(part), Some(much))),
            }
        }
        for (_, s, e) in times {
            page.mark(at, lo + s, lo + e);
        }
        page.all_in(at, re!(plain_rate!()));
    }
    // Two sentences may each say the same thing of the later hours.
    let later: Vec<Option<i128>> = groups
        .iter()
        .filter(|(p, _)| *p == Some(Part::Later))
        .map(|(_, m)| *m)
        .collect();
    let first: Vec<Option<i128>> = groups
        .iter()
        .filter(|(p, _)| *p == Some(Part::First))
        .map(|(_, m)| *m)
        .collect();
    let loose: Vec<Option<i128>> = groups
        .iter()
        .filter(|(p, _)| p.is_none())
        .map(|(_, m)| *m)
        .collect();
    match (first.as_slice(), later.as_slice(), loose.as_slice()) {
        ([] | [None], [Some(times)], []) if !waiver && per_shift => {
            let hours = threshold?;
            (120..=900)
                .contains(&hours)
                .then_some(Plan::Overtime(hours, *times))
        }
        // Overtime on top of one rate for all hours needs a rule of its own.
        ([], [], [Some(times)]) if !later_rule => Some(Plan::Flat(*times)),
        ([], [], []) if plain => Some(Plan::Flat(100)),
        _ => None,
    }
}

/// The days each pay rule covers and the rule.
pub(super) fn read_plans(doc: &Doc, page: &mut Page) -> Option<Vec<([bool; 7], Plan)>> {
    const WEEKEND: [bool; 7] = [false, false, false, false, false, true, true];
    let paying = re!(
        r"(?i)\b(?:rates?|times|double[- ]?(?:time|pay|rate)?|doubled|twice|triple|overtime|time[- ]and[- ]a[- ]half|treble|\d{3} ?%|rules? ?\(?\w{0,4}\)? (?:does|do|is|are))\b"
    );
    // Stretches of text, each with the days it speaks of.
    type Stretch = ([bool; 7], Vec<(usize, usize, usize)>);
    let mut found: Vec<Stretch> = Vec::new();
    let mut dayless: Vec<(usize, usize, usize)> = Vec::new();
    let mut elsewhere: Option<Vec<(usize, usize, usize)>> = None;
    let mut holiday: Option<[bool; 7]> = None;
    for at in 0..page.len() {
        let text = page.text(at);
        let mut days: Vec<([bool; 7], usize, usize)> = day_groups(text);
        for m in re!(r"(?i)\b(week-?days?|week-?ends?|during the week|on the other days|(?:on )?(?:any|every|all) other days?|(?:on )?the (?:other|remaining) days|the rest of the week)\b").find_iter(text) {
            let word = m.as_str().to_ascii_lowercase();
            let set = if word.starts_with("weekd") || word.starts_with("week-d") || word == "during the week" {
                [true, true, true, true, true, false, false]
            } else if word.starts_with("week") {
                WEEKEND
            } else {
                [false; 7]
            };
            days.push((set, m.start(), m.end()));
        }
        days.sort_by_key(|(_, start, _)| *start);
        // "Any day except Sunday" is every other day.
        for (set, start, _) in &mut days {
            let head = text.get(..*start)?;
            if let Some(m) = re!(r"(?i)\b(?:every|any|all|each|on)(?: other)? days?(?: of the week)?,? (?:except|but|other than|apart from|besides)(?: for)?(?: on)? $").find(head) {
                for day in set.iter_mut() {
                    *day = !*day;
                }
                *start = m.start();
            }
        }
        // One group told twice: "the weekend (Saturday and Sunday)".
        days.dedup_by(|b, a| {
            let gap = text.get(a.2..b.1).unwrap_or("x");
            let same = a.0 == b.0
                && b.0 != [false; 7]
                && re!(r"^(?:,|,? \(|, on|,? i\.e\.,?|,? that is,?| on| -)? ?$").is_match(gap);
            if same {
                a.2 = b.2;
            }
            same
        });
        if page.touched(at) && days.is_empty() {
            continue;
        }
        if !paying.is_match(text) || re!(r"\$").is_match(text) {
            // A holiday in the week may be announced before the rule.
            if let [(set, start, end)] = days.as_slice() {
                if re!(r"(?i)\bholiday\b").is_match(text)
                    && !re!(r"(?i)\b(?:not|no|paid|pay|hours?|shifts?)\b|\d").is_match(
                        re!(r"(?i)\b(?:payroll|gross pay)\b")
                            .replace_all(text, "")
                            .as_ref(),
                    )
                {
                    holiday = Some(*set);
                    page.mark(at, *start, *end);
                    page.excuse(at, &["holiday", "public", "bank", "had"]);
                }
            }
            continue;
        }
        if days.is_empty() {
            // More about the days just spoken of, or a rule for them all.
            let stretch = (at, 0, text.len());
            match found.last_mut() {
                Some((_, places)) if elsewhere.is_none() => places.push(stretch),
                _ => dayless.push(stretch),
            }
            continue;
        }
        // Each group of days owns the text up to the next group; text
        // before the first belongs to the first, and a lone group owns
        // its sentence.
        let mut lo = 0;
        for (i, (set, start, end)) in days.iter().enumerate() {
            let hi = days.get(i + 1).map_or(text.len(), |next| next.1);
            let place = (at, lo, hi);
            // Text before a second group must close with it or before it.
            if i == 0 && days.len() > 1 && !multiples(text.get(..*start)?)?.is_empty() {
                return None;
            }
            page.mark(at, *start, *end);
            if *set == [false; 7] {
                if elsewhere.replace(vec![place]).is_some() {
                    return None;
                }
            } else if let Some((_, places)) = found.iter_mut().find(|(known, _)| known == set) {
                places.push(place);
            } else {
                found.push((*set, vec![place]));
            }
            lo = hi;
        }
    }
    let mut covered = [false; 7];
    for (set, _) in &found {
        for (slot, day) in covered.iter_mut().zip(set) {
            if *slot && *day {
                return None;
            }
            *slot |= *day;
        }
    }
    // A holiday spoken of must be a day with a rule of its own.
    if holiday.is_some_and(|set| !found.iter().any(|(known, _)| *known == set)) {
        return None;
    }
    let mut waived = Vec::new();
    let mut plans = Vec::new();
    // "Everything was paid twice" would hold for the days with rules too.
    let vague = elsewhere.is_none() && covered != [false; 7];
    let rest = match (elsewhere, dayless.is_empty()) {
        (Some(mut places), _) => {
            places.extend(dayless);
            Some(places)
        }
        (None, false) => Some(dayless),
        (None, true) => None,
    };
    let general = rest.is_some();
    if let Some(places) = rest {
        let rule = plan(page, &places, &mut waived)?;
        if (vague || covered == [true; 7]) && matches!(rule, Plan::Flat(times) if times != 100)
            || covered == [true; 7] && matches!(rule, Plan::Overtime(..))
        {
            return None;
        }
        plans.push((covered.map(|day| !day), rule));
        excuse_plan(page, &places);
    }
    for (set, places) in found {
        let before = waived.len();
        let rule = plan(page, &places, &mut waived)?;
        // Set against a general rule, a day's own multiple must be said
        // to hold for all its hours.
        if general && waived.len() == before && matches!(rule, Plan::Flat(times) if times != 100) {
            let whole = places.iter().any(|(at, lo, hi)| {
                page.text(*at).get(*lo..*hi).is_some_and(|t| {
                    re!(r"(?i)\b(?:all|every|each|whole|entire|any|throughout)\b").is_match(t)
                })
            });
            if !whole {
                return None;
            }
        }
        excuse_plan(page, &places);
        plans.push((set, rule));
    }
    // A rule set aside must be the one for later hours.
    let over: Vec<(i64, i128)> = plans
        .iter()
        .filter_map(|(_, plan)| match plan {
            Plan::Overtime(hours, times) => Some((*hours, *times)),
            Plan::Flat(_) => None,
        })
        .collect();
    for (at, lo, hi) in waived {
        let text = page.text(at).get(lo..hi)?;
        if re!(r"(?i)\b(?:break|unpaid|lunch|rest|deduct\w*|minutes?)\b").is_match(text) {
            return None;
        }
        // "The rule about ties was dropped" is no rule of pay.
        if re!(r"(?i)\brules? (?:about|on|for|of) (?:the |a |an )?([a-z]+)")
            .captures_iter(text)
            .filter_map(|c| c.get(1))
            .any(|word| {
                !re!(r"(?i)^(?:overtime|extra|long|time|daily|hours?|additional|more|paid)")
                    .is_match(word.as_str())
            })
        {
            return None;
        }
        for c in
            re!(r"(?i)\b(?:rule|step|point) ?(?:\(([ivx]{1,4}|[a-h]|\d)\)|(\d)\b)|(\d+(?:\.\d+)?)")
                .captures_iter(text)
        {
            let known = if let Some(mark) = c.get(1).or(c.get(2)) {
                numbered(doc, mark.as_str()).is_some_and(|line| {
                    !multiples(line).unwrap_or_default().is_empty()
                        && !re!(r"(?i)\b(?:break|unpaid)\b").is_match(line)
                })
            } else {
                let said = scaled(c.get(3)?.as_str(), 2)?;
                over.iter()
                    .any(|(hours, times)| said == *times || said * 60 == i128::from(*hours) * 100)
            };
            if !known {
                return None;
            }
        }
        page.mark(at, lo, hi);
    }
    (!plans.is_empty()).then_some(plans)
}

fn excuse_plan(page: &mut Page, places: &[(usize, usize, usize)]) {
    for (at, _, _) in places {
        page.excuse(*at, PLAN_NOISE);
    }
}

/// The list item that carries a given number or letter.
fn numbered<'a>(doc: &Doc<'a>, mark: &str) -> Option<&'a str> {
    doc.prose.iter().flatten().copied().find(|line| {
        re!(r"^(?i:rule |step )?\(?(\d{1,2}|[a-z]|[ivx]{1,4})[.):]")
            .captures(line)
            .and_then(|c| c.get(1))
            .is_some_and(|m| m.as_str().eq_ignore_ascii_case(mark))
    })
}
