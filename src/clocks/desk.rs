//! Second reader for "the nth working day after a date" with a weekly
//! range of open days and listed closed dates.

use super::calendar::{day_number, iso, weekday_of};
use super::common::Form;
use super::plain::{Leave, Page};
use super::read::{akin, Kind, Line, Tok};
use super::vet::around;
use super::yearly::dated;

pub(super) const SHUT: &[&str] = &[
    "closed",
    "shut",
    "shuts",
    "closes",
    "close",
    "closure",
    "closures",
    "except",
    "excluding",
    "holiday",
    "holidays",
    "exception",
];
pub(super) const OPEN: &[&str] = &[
    "open", "opens", "work", "works", "working", "operate", "operates", "sit", "sits", "trade",
    "trades", "serve", "serves",
];
pub(super) const WORDS: &[&str] = &[
    "office",
    "open",
    "opens",
    "opening",
    "closed",
    "weekdays",
    "weekday",
    "public",
    "deals",
    "deal",
    "operates",
    "operate",
    "sits",
    "sit",
    "business",
    "working",
    "days",
    "handed",
    "hand",
    "lodged",
    "filed",
    "files",
    "submitted",
    "received",
    "delivered",
    "dropped",
    "sent",
    "brought",
    "brings",
    "gives",
    "given",
    "placed",
    "issued",
    "answered",
    "answers",
    "settled",
    "cleared",
    "returned",
    "dispatched",
    "released",
    "heard",
    "ready",
    "promised",
    "request",
    "application",
    "decision",
    "reply",
    "addition",
    "also",
    "off",
    "back",
    "itself",
    "stays",
    "being",
    "counted",
    "count",
    "counts",
    "counting",
    "excluded",
    "included",
    "extra",
    "additional",
    "service",
    "customer",
    "document",
    "form",
    "paper",
    "mrs",
    "mr",
    "ms",
    "dr",
    "near",
    "promise",
    "says",
    "arrives",
    "arrive",
    "arrived",
    "processing",
    "processed",
    "handled",
    "out",
    "in",
    "send",
    "sends",
    "weekly",
    "week",
    "year",
    "month",
    "through",
    "zero",
    "starting",
    "start",
    "starts",
    "run",
    "runs",
    "happen",
    "falls",
    "fall",
    "accepts",
    "accept",
    "accepted",
    "accepting",
    "stamped",
    "stamp",
    "signed",
    "renewal",
    "hand-in",
    "drop-off",
    "drop",
    "dates",
    "due",
    "posted",
    "post",
    "mailed",
    "presented",
    "registered",
    "logged",
    "entered",
    "booked",
    "collected",
    "collect",
    "collection",
    "completed",
    "complete",
    "finished",
    "approved",
    "granted",
    "sealed",
    "sees",
    "see",
    "taken",
    "takes",
    "repaired",
    "mended",
    "replies",
    "replied",
    "responds",
    "responded",
    "lab",
    "laboratory",
    "centre",
    "center",
    "court",
    "registry",
    "library",
    "archive",
    "bureau",
    "clerk",
    "staff",
    "counter",
    "sample",
    "samples",
    "submission",
    "delivery",
    "went",
    "order",
    "orders",
    "supplier",
    "parts",
    "ordered",
    "left",
    "analysed",
    "analyzed",
    "tested",
    "examined",
    "inspected",
    "paid",
    "date",
    "receipt",
    "issue",
    "rang",
    "called",
    "phoned",
    "come",
    "comes",
    "coming",
];

pub(super) fn desk(page: &mut Page) -> Option<String> {
    if page.form != Form::Date {
        return None;
    }
    let kind = |page: &Page, l: usize, i: usize| page.tok(l, i).map(|t| t.kind.clone());
    let (mut week, mut start, mut nth): (Option<(i128, i128)>, Option<i128>, Option<i128>) =
        (None, None, None);
    let mut shut: Vec<(i128, i128)> = Vec::new();
    for l in 0..page.lines.len() {
        let n = page.lines.get(l)?.toks.len();
        let mut i = 0;
        while i < n {
            let text = page.text(l, i).to_string();
            // "Monday to Friday"
            if let (Some(Kind::Day(a)), "to" | "through" | "until" | "till", Some(Kind::Day(b))) =
                (kind(page, l, i), page.text(l, i + 1), kind(page, l, i + 2))
            {
                if week.replace((a, b)).is_some_and(|w| w != (a, b)) {
                    return None;
                }
                page.mark(l, i, 3);
                i += 3;
                continue;
            }
            if text == "weekdays" && week.replace((0, 4)).is_some_and(|w| w != (0, 4)) {
                return None;
            }
            // The one full date is the day the count starts from.
            let day = match kind(page, l, i) {
                Some(Kind::Day(d)) => Some(d),
                _ => None,
            };
            let at = i + usize::from(day.is_some());
            if let Some((m, d, year, len)) = dated(page, l, at) {
                if let Some(y) = year {
                    let number = day_number(y, m, d)?;
                    if day.is_some_and(|w| w != weekday_of(number)) || start.is_some() {
                        return None;
                    }
                    start = Some(number);
                    page.mark(l, i, at + len - i);
                } else {
                    day.is_none().then_some(())?;
                    // A date without a year must be governed by a closing word.
                    let mut first = i;
                    while first >= 2
                        && page.marked(l, first - 1)
                        && matches!(page.text(l, first - 1), "and" | "on")
                    {
                        first -= 1;
                    }
                    let listed = first > 0
                        && page.marked(l, first - 1)
                        && shut.last().is_some()
                        && !SHUT.contains(&page.text(l, first - 1))
                        && !OPEN.contains(&page.text(l, first - 1));
                    if !listed {
                        let denied = |k: usize| {
                            (1..=3).any(|b| {
                                let w = page.text(l, k.wrapping_sub(b));
                                w == "not" || w.ends_with("n't")
                            })
                        };
                        let polar = |k: &usize| {
                            let w = page.text(l, *k);
                            SHUT.contains(&w) || OPEN.contains(&w)
                        };
                        // "Works Monday to Friday, but not on 5 October".
                        let bare = |b: usize| i >= b && page.text(l, i - b) == "not";
                        if (page.text(l, i.wrapping_sub(1)) == "on" && bare(2)) || bare(1) {
                            shut.push((m, d));
                            let back = 1 + usize::from(!bare(1));
                            page.mark(l, i - back, back + len);
                            let mut k = i + len;
                            while matches!(page.text(l, k), "or" | "and" | "on" | "nor") {
                                page.mark(l, k, 1);
                                k += 1;
                            }
                            i = k;
                            continue;
                        }
                        let gov = (0..i)
                            .rev()
                            .find(polar)
                            .or_else(|| (i + len..n).find(polar))?;
                        let word = page.text(l, gov);
                        (SHUT.contains(&word) || denied(gov)).then_some(())?;
                        // "Closed except on 3 April" means open then.
                        let except = (0..i)
                            .rev()
                            .find(|k| matches!(page.text(l, *k), "except" | "excluding"));
                        let turned = except.and_then(|k| (0..k).rev().find(polar));
                        if turned.is_some_and(|k| SHUT.contains(&page.text(l, k)) || denied(k)) {
                            return None;
                        }
                        // "..., when it does not sit": the closure said again after the list.
                        let again = (i + len..n).find(polar).filter(|k| *k != gov);
                        let again =
                            again.filter(|k| SHUT.contains(&page.text(l, *k)) || denied(*k));
                        page.mark(l, gov, 1);
                        if let Some(again) = again {
                            {
                                page.mark(l, again, 1);
                                for b in 1..=3 {
                                    let w = page.text(l, again.wrapping_sub(b)).to_string();
                                    if w == "not" || w.ends_with("n't") {
                                        page.mark(l, again - b, 1);
                                    }
                                }
                            }
                        }
                        // "except that it is closed on": one exception, said twice.
                        for k in 0..i {
                            if matches!(page.text(l, k), "except" | "excluding") {
                                page.mark(l, k, 1);
                            }
                        }
                        if gov > 0 && matches!(page.text(l, gov - 1), "extra" | "additional") {
                            page.mark(l, gov - 1, 1);
                        }
                        for b in 1..=3 {
                            let w = page.text(l, gov.wrapping_sub(b)).to_string();
                            if w == "not" || w.ends_with("n't") {
                                page.mark(l, gov - b, 1);
                            }
                        }
                    }
                    shut.push((m, d));
                    page.mark(l, i, len);
                    // The commas and "and" of the list belong to it.
                    let mut k = i + len;
                    while matches!(page.text(l, k), "and" | "on") {
                        page.mark(l, k, 1);
                        k += 1;
                    }
                }
                i = at + len;
                continue;
            }
            // "the 14th day on which the registry is open after the filing day"
            if let Some(Kind::Ord(k)) = kind(page, l, i).filter(|_| text != "first") {
                let (_, end) = page.clause(l, i);
                let rest: Vec<&str> = (i + 1..end).map(|j| page.text(l, j)).collect();
                let day = rest.iter().position(|w| *w == "day")?;
                let after = rest
                    .iter()
                    .position(|w| matches!(*w, "after" | "following"))?;
                let worked = rest
                    .iter()
                    .take(after)
                    .any(|w| matches!(*w, "working" | "business" | "open" | "opening"));
                if day > 2 || after < day || !worked || nth.replace(k).is_some() {
                    return None;
                }
                page.mark(l, i, 1);
                page.mark(l, i + 1 + after, 1);
                i += 1;
                continue;
            }
            // "the filing day itself counts as day zero, not day one"
            if matches!(
                text.as_str(),
                "count" | "counts" | "counted" | "counting" | "excluded" | "included"
            ) {
                let (from, _) = page.clause(l, i);
                let to = n;
                page.mark(l, i, 1);
                // Said of the counting itself, or of the number it gives:
                // "is not counted", "is day zero, not day one".
                let mut out = text == "excluded";
                for k in from..to {
                    let w = page.text(l, k).to_string();
                    let deny = w == "not" || w.ends_with("n't") || w == "without";
                    out |= deny && k < i;
                    let number = match kind(page, l, k) {
                        Some(Kind::Num(q)) => q.whole(),
                        _ => None,
                    };
                    let refused = (1..=2).any(|b| page.text(l, k.wrapping_sub(b)) == "not");
                    match number {
                        Some(0) => out = !refused,
                        // "Does not count as one of the ten".
                        Some(q) if q > 1 => (number == nth).then_some(())?,
                        _ => {}
                    }
                    if deny || number.is_some() {
                        page.mark(l, k, 1);
                    }
                }
                // "The day after the hand-in day" and "the hand-in day is day
                // one" do not fit together.
                out.then_some(())?;
            }
            i += 1;
        }
    }
    let ((from, to), start, nth) = (week?, start?, nth?);
    if !shut.is_empty() {
        for words in [
            "except on public holidays",
            "except public holidays",
            "excluding public holidays",
            "except on holidays",
        ] {
            page.phrase(&words.split(' ').collect::<Vec<_>>());
        }
    }
    // "... and never at weekends" repeats a week without them.
    if from <= to && to < 5 {
        for denial in ["never", "not", "closed", "shut"] {
            for place in ["at", "on"] {
                for end in ["weekends", "weekend"] {
                    page.phrase(&[denial, place, end]);
                    page.phrase(&[denial, place, "the", end]);
                }
            }
        }
    }
    // "except that it is closed on ...": the exception is the closed dates.
    let leave = Leave {
        words: WORDS,
        strangers: true,
        kin: &[],
        echo: true,
        strict: false,
        early: &[],
    };
    page.settled(&leave).then_some(())?;
    let open = |number: i128| {
        let day = weekday_of(number);
        let weekly = if from <= to {
            (from..=to).contains(&day)
        } else {
            day >= from || day <= to
        };
        let date = super::calendar::civil(number).map(|(_, m, d)| (m, d));
        weekly && date.is_some_and(|d| !shut.contains(&d))
    };
    let mut left = nth;
    let mut day = start;
    if !(0..=1000).contains(&left) {
        return None;
    }
    let mut guard = 0;
    while left > 0 {
        day += 1;
        guard += 1;
        if guard > 5000 {
            return None;
        }
        if open(day) {
            left -= 1;
        }
    }
    iso(day)
}

/// Words that tell how the paper came in: the day the count starts from.
const COMING: &[&str] = &[
    "handed",
    "hand",
    "hand-in",
    "lodged",
    "lodging",
    "filed",
    "files",
    "filing",
    "submitted",
    "submits",
    "submission",
    "received",
    "receives",
    "receipt",
    "delivered",
    "delivery",
    "dropped",
    "drop-off",
    "sent",
    "send",
    "sends",
    "brought",
    "brings",
    "gives",
    "gave",
    "given",
    "giving",
    "placed",
    "places",
    "arrives",
    "arrive",
    "arrived",
    "arrival",
    "comes",
    "came",
    "left",
    "leaves",
    "put",
    "puts",
    "posted",
    "presented",
    "registered",
    "logged",
    "entered",
    "booked",
    "collected",
    "accepted",
    "deposited",
    "made",
    "makes",
    "took",
    "takes",
    "taken",
    "signed",
    "ordered",
    "went",
    "start",
    "starts",
    "starting",
    "dated",
    "goes",
    "rang",
    "called",
    "phoned",
    "rings",
    "phones",
    "reported",
];

/// A start day with no word of coming in, or a closure without its date.
pub(super) fn odd(page: &Page) -> bool {
    // The question must ask for the very thing that takes the nth day.
    let counts = |line: &Line| {
        (0..line.toks.len()).any(|i| {
            let ranked = matches!(
                line.toks.get(i).map(|t| &t.kind),
                Some(Kind::Ord(_) | Kind::Num(_))
            );
            ranked
                && (i + 1..i + 7)
                    .any(|k| matches!(line.text(k), "working" | "business" | "open" | "opening"))
        })
    };
    // "Closed Monday to Friday": the week turned round.
    let turned = |line: &Line| {
        (0..line.toks.len()).any(|i| {
            let day = |k: usize| matches!(line.toks.get(k).map(|t| &t.kind), Some(Kind::Day(_)));
            let at = i + 1 + usize::from(matches!(line.text(i + 1), "from" | "on"));
            SHUT.contains(&line.text(i))
                && day(at)
                && matches!(line.text(at + 1), "to" | "through" | "until")
                && day(at + 2)
        })
    };
    if page.lines.iter().any(turned) {
        return true;
    }
    let mut told: Vec<&str> = Vec::new();
    for line in page.lines.iter().filter(|x| counts(x)) {
        // Neither the words about the start day nor those after "after" tell it.
        let year = |t: &Tok| {
            matches!(t.kind, Kind::Num(_)) && t.text.len() == 4 && t.text.starts_with(['1', '2'])
        };
        let from = line.toks.iter().position(year).map_or(0, |i| i + 1);
        let mut aside = false;
        for t in line.toks.iter().skip(from) {
            aside |= matches!(t.text.as_str(), "after" | "following");
            if !aside {
                told.push(&t.text);
            }
            aside &= !t.stop;
        }
    }
    let strange = |t: &Tok| {
        let w = t.text.as_str();
        t.word() && (w.ends_with("ed") || COMING.contains(&w)) && !told.iter().any(|x| akin(x, w))
    };
    if page
        .lines
        .iter()
        .any(|x| x.asks && !counts(x) && x.toks.iter().any(strange))
    {
        return true;
    }
    // "Rejected on the 9th working day": not when the thing is ready.
    let done = [
        "ready",
        "done",
        "finished",
        "completed",
        "complete",
        "completes",
        "repaired",
        "fixed",
        "mended",
        "cleaned",
        "serviced",
        "returned",
        "promised",
        "back",
        "delivered",
        "collected",
        "available",
        "released",
        "dispatched",
        "sent",
        "issued",
        "printed",
        "made",
        "shipped",
        "processed",
        "finish",
        "finishes",
        "give",
        "gives",
        "returns",
        "return",
        "promise",
        "promises",
        "have",
        "has",
        "collect",
        "due",
        "handed",
        "bound",
        "framed",
    ];
    let spoiled = told.iter().any(|w| w.ends_with("ed")) && !told.iter().any(|w| done.contains(w));
    // "Settlement date?", "the date of dispatch": the deed named as a thing.
    let deeds = |line: &Line| {
        (0..line.toks.len()).any(|i| {
            let the = usize::from(line.text(i + 2) == "the");
            let name = match (line.text(i), line.text(i + 1)) {
                (w, "date") => w,
                ("date", "of") => line.text(i + 2 + the),
                _ => return false,
            };
            let formed = ["ment", "tion", "sion", "patch", "ery", "val", "sal"]
                .iter()
                .any(|end| name.ends_with(end));
            let root = name.get(..4).unwrap_or(name);
            formed && !told.iter().any(|w| w.starts_with(root))
        })
    };
    let waiting = |line: &Line| line.has_any(&["ready", "collect", "pick"]);
    if page
        .lines
        .iter()
        .any(|x| !counts(x) && (deeds(x) || x.asks && spoiled && waiting(x)))
    {
        return true;
    }
    page.lines.iter().any(|line| {
        let n = line.toks.len();
        let year = |i: &usize| {
            matches!(line.toks.get(*i).map(|t| &t.kind), Some(Kind::Num(_)))
                && line.text(*i).len() == 4
                && line.text(*i).starts_with(['1', '2'])
        };
        let bare = (0..n)
            .filter(year)
            .any(|i| !around(line, i).iter().any(|w| COMING.contains(w)));
        let shut = (0..n).find(|i| SHUT.contains(&line.text(*i)));
        let vague = shut.is_some_and(|k| {
            (k + 1..n).any(|i| {
                let named = line.toks.get(i).is_some_and(|t| t.word() && t.proper());
                matches!(line.text(i), "for" | "over")
                    || (named && matches!(line.before(i), "at" | "on" | "and" | "or"))
            })
        });
        // "The hand-in day is day one": counted after all.
        let one = (1..n).any(|i| {
            matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Num(q)) if q.whole() == Some(1))
                && line.before(i) == "day"
                && !(1..=3).any(|b| i.checked_sub(b).is_some_and(|k| line.text(k) == "not"))
        });
        bare || vague || one
    })
}
