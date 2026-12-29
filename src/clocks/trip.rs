//! Second reader for a journey across time zones: a start by one place's
//! clocks, lengths of time that follow one another, and the day and time by
//! another place's clocks at the end.

use super::calendar::weekday_title;
use super::common::{hhmm, Form, Q};
use super::plain::{proper_names, Leave, Page};
use super::read::{named, risky, Kind};
use super::vet::around;

/// Words of travelling: a length of time beside one is part of the way.
const JOURNEY: &[&str] = &[
    "flight",
    "flights",
    "flies",
    "fly",
    "flying",
    "flew",
    "takes",
    "take",
    "took",
    "lasts",
    "last",
    "lasted",
    "leg",
    "legs",
    "journey",
    "trip",
    "crossing",
    "stage",
    "plane",
    "air",
    "travels",
    "travel",
    "travelled",
    "ride",
    "drive",
    "voyage",
    "sail",
    "sails",
    "airborne",
    "spends",
    "duration",
    "hop",
    "stretch",
    "step",
    "after",
    "goes",
    "flown",
];

/// Words of arriving.
const COMING: &[&str] = &[
    "lands", "land", "landed", "arrives", "arrive", "arrived", "arriving", "landing", "reaches",
    "reach", "reached", "touches",
];

pub(super) const WAITS: &[&str] = &[
    "wait",
    "waits",
    "waiting",
    "waited",
    "layover",
    "stopover",
    "ground",
    "connection",
    "change",
    "changing",
    "changes",
    "stop",
    "sits",
    "sit",
    "spends",
    "spend",
    "pause",
    "transfer",
    "transit",
];
pub(super) const WORDS: &[&str] = &[
    "change",
    "changes",
    "plane",
    "planes",
    "flight",
    "flights",
    "flies",
    "fly",
    "flying",
    "flew",
    "plane",
    "planes",
    "airport",
    "airports",
    "leaves",
    "leave",
    "departs",
    "depart",
    "departure",
    "off",
    "lands",
    "land",
    "landing",
    "landed",
    "arrives",
    "arrive",
    "arrival",
    "arriving",
    "touch",
    "touches",
    "lasts",
    "lasting",
    "duration",
    "air",
    "trip",
    "journey",
    "travels",
    "travel",
    "travelling",
    "traveling",
    "route",
    "itinerary",
    "origin",
    "destination",
    "zone",
    "zones",
    "run",
    "runs",
    "show",
    "shows",
    "weekday",
    "boards",
    "board",
    "boarding",
    "leg",
    "legs",
    "another",
    "direct",
    "starts",
    "start",
    "begins",
    "reaches",
    "reach",
    "heads",
    "year",
    "connecting",
    "onward",
    "long",
    "sister",
    "visit",
    "lives",
    "show",
    "showing",
    "by",
    "season",
    "clock",
    "set",
    "week",
    "next",
    "business",
    "passenger",
    "aircraft",
    "unloaded",
    "loaded",
    "refuelled",
    "refueled",
    "refuelling",
    "refueling",
    "serviced",
    "cleaned",
    "inspected",
    "changing",
    "spends",
    "spend",
    "anywhere",
    "everywhere",
    "pick",
    "collect",
    "meet",
    "lecture",
    "touched",
    "step",
    "steps",
    "scheduled",
    "last",
    "held",
    "flown",
    "stored",
    "kept",
    "rang",
    "rings",
    "phoned",
    "phones",
    "called",
];

pub(super) fn trip(page: &mut Page) -> Option<String> {
    if page.form != Form::DayClock {
        return None;
    }
    page.phrases(&[
        "next week",
        "next month",
        "next year",
        "this week",
        "after a wait",
        "neither place changes its clocks",
        "neither place ever changes its clocks",
        "neither city changes its clocks",
        "neither city ever changes its clocks",
        "neither town changes its clocks",
        "neither town ever changes its clocks",
        "neither country changes its clocks",
        "neither country ever changes its clocks",
        "nobody changes their clocks",
        "nobody changes their clocks for summer",
        "nobody changes their clocks for the summer",
        "nobody changes the clocks",
        "nobody changes its clocks",
        "no one changes their clocks",
        "no one changes the clocks",
        "no one changes its clocks",
        "during the year",
        "during the week",
        "never changed",
        "never change",
        "never changes",
        "never varied",
        "no seasonal changes",
        "all year round",
        "before it reached",
        "before it reaches",
        "before reaching",
        "before it landed",
        "before it lands",
        "before landing",
    ]);
    page.labels(&["flight", "leg", "stage", "step", "part", "train", "gate"]);
    let all = proper_names(&page.lines);
    // Offsets: "<place> ... <length> ahead of|behind <place>".
    let mut links: Vec<(usize, usize, Q)> = Vec::new();
    let mut total = Q::ZERO;
    let mut legs = 0;
    let (mut start, mut origin) = (None, None);
    let mut asked: Vec<usize> = Vec::new();
    let mut resting: Vec<usize> = Vec::new();
    let mut questions = 0;
    // The places on the way, and how many stretches are travel.
    let mut visited: Vec<usize> = Vec::new();
    let mut travels = 0;
    let mut later = false;
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        let n = line.toks.len();
        // Where each place is mentioned in this sentence.
        let mut places: Vec<(usize, usize, usize)> = Vec::new();
        let mut i = 0;
        while i < n {
            match named(line, i, &all) {
                Some((index, len)) => {
                    places.push((i, len, index));
                    i += len;
                }
                None => i += 1,
            }
        }
        let asks = line.asks
            || matches!(
                page.text(l, 0),
                "give" | "state" | "find" | "calculate" | "determine" | "required" | "write"
            ) && line.has("time");
        // "Give the answer one hour later": an order holds no journey time.
        let bids = [
            "give", "answer", "reply", "write", "state", "say", "add", "take", "use", "report",
            "respond",
        ];
        if bids.contains(&page.text(l, 0)) && line.spans() > 0 {
            return None;
        }
        let rests = line.has_any(WAITS);
        let mut spans: Vec<(usize, Q)> = Vec::new();
        let (mut clock, mut day) = (None, None);
        for (i, tok) in line.toks.iter().enumerate() {
            match &tok.kind {
                Kind::Span(q) => spans.push((i, *q)),
                Kind::Clock(m) => {
                    if clock.replace((i, *m)).is_some() {
                        return None;
                    }
                }
                Kind::Day(d) if day.replace((i, *d)).is_some() => return None,
                _ => {}
            }
        }
        let mut marks: Vec<(usize, usize)> = Vec::new();
        let mut floor = 0;
        for (at, length) in spans {
            let way = page.text(l, at + 1);
            if matches!(way, "ahead" | "behind") {
                let from = places.iter().rev().find(|p| p.0 < at && p.0 >= floor)?;
                let to = places.iter().find(|p| p.0 > at + 1)?;
                let next = line
                    .toks
                    .iter()
                    .enumerate()
                    .find(|(k, t)| *k > at && matches!(t.kind, Kind::Span(_)));
                if from.2 == to.2 || next.is_some_and(|(k, _)| k < to.0) {
                    return None;
                }
                let shift = if way == "ahead" {
                    length
                } else {
                    Q::ZERO.minus(length)?
                };
                links.push((from.2, to.2, shift));
                marks.push((at, 2));
                floor = to.0 + to.1;
            } else {
                // Any other length of time is a stretch of the journey.
                if asks && !line.asks {
                    return None;
                }
                // "A day has 20 hours here", "take 15 minutes off", "but one
                // hour later": no word of travelling or waiting goes with it.
                let moving = line.has_any(JOURNEY) || line.has_any(WAITS) || line.has_any(COMING);
                if !moving
                    || matches!(
                        page.text(l, at.wrapping_sub(1)),
                        "but" | "plus" | "or" | "minus"
                    )
                {
                    return None;
                }
                total = total.plus(length)?;
                let (from, to) = page.clause(l, at);
                let joint = |k: &usize| matches!(page.text(l, *k), "and" | "then" | "before");
                let from = (from..at).rev().find(joint).unwrap_or(from);
                let to = (at..to).find(joint).unwrap_or(to);
                travels += usize::from(!(from..to).any(|k| WAITS.contains(&page.text(l, k))));
                legs += 1;
                marks.push((at, 1));
                // "Lands after 6 hours": the length of the stretch itself.
                if page.text(l, at.wrapping_sub(1)) == "after" {
                    marks.push((at - 1, 1));
                }
                if page.text(l, at + 1) == "later" {
                    // "The flight is one day later" is no stretch of it.
                    line.has_any(COMING).then_some(())?;
                    marks.push((at + 1, 1));
                }
                for (i, tok) in line.toks.iter().enumerate() {
                    if WAITS.contains(&tok.text.as_str())
                        || (matches!(tok.text.as_str(), "before" | "after") && rests)
                    {
                        marks.push((i, 1));
                    }
                }
            }
        }
        if let (Some((ci, minutes)), Some((di, d))) = (clock, day) {
            if start.replace(d * 1440 + minutes).is_some() {
                return None;
            }
            // Whose clocks the start is told by: "Vostro time", or the one
            // place the traveller leaves from.
            let timed = |p: &&(usize, usize, usize)| page.text(l, p.0 + p.1) == "time";
            let left = |p: &&(usize, usize, usize)| {
                matches!(
                    page.text(l, p.0.wrapping_sub(1)),
                    "from" | "leaves" | "leave" | "departs" | "depart" | "of"
                )
            };
            let mut zone: Vec<usize> = places.iter().filter(timed).map(|p| p.2).collect();
            if zone.is_empty() {
                zone = places.iter().filter(left).map(|p| p.2).collect();
            }
            if zone.is_empty() {
                // "Leaves at 23:05 local time and reaches Ferrin": not there.
                let reached = |p: &&(usize, usize, usize)| {
                    let lead = page.text(l, p.0.wrapping_sub(1));
                    matches!(
                        lead,
                        "to" | "for" | "towards" | "into" | "reach" | "reaches" | "reached"
                    ) || (matches!(lead, "in" | "at")
                        && matches!(
                            page.text(l, p.0.wrapping_sub(2)),
                            "lands" | "land" | "landed" | "arrives" | "arrived" | "landing"
                        ))
                };
                zone = places.iter().filter(|p| !reached(p)).map(|p| p.2).collect();
            }
            zone.dedup();
            let [only] = zone.as_slice() else {
                return None;
            };
            origin = Some(*only);
            marks.push((ci, 1));
            marks.push((di, 1));
        } else if clock.is_some() || day.is_some() {
            return None;
        }
        for (i, tok) in line.toks.iter().enumerate() {
            let counted = matches!(tok.kind, Kind::Ord(_))
                && matches!(page.text(l, i + 1), "flight" | "leg" | "plane" | "stage");
            if counted {
                marks.push((i, 1));
            }
        }
        if asks {
            questions += 1;
            // "If a flight leaves Arkhaven at 13:25 on Monday, what ...": the
            // start told in the question is not what it asks about.
            let started = clock.is_some();
            asked.extend(
                places
                    .iter()
                    .map(|p| p.2)
                    .filter(|p| !started || Some(*p) != origin),
            );
            if started && page.text(l, 0) == "if" {
                marks.push((0, 1));
            }
            if line.toks.iter().any(|t| matches!(t.kind, Kind::Ord(1))) {
                return None;
            }
        } else {
            // The place named next to a word of waiting, within its clause.
            for (i, tok) in line.toks.iter().enumerate() {
                if !WAITS.contains(&tok.text.as_str()) {
                    continue;
                }
                let (from, to) = page.clause(l, i);
                // "Waits 2 hours there and then flies on to ...".
                let joint = |k: &usize| {
                    matches!(
                        page.text(l, *k),
                        "and"
                            | "then"
                            | "before"
                            | "she"
                            | "he"
                            | "it"
                            | "they"
                            | "i"
                            | "we"
                            | "you"
                    )
                };
                let to = (i..to).find(joint).unwrap_or(to);
                // "With one connection, at Astrid Point".
                let named_next = |p: &&(usize, usize, usize)| {
                    tok.stop && p.0 == i + 2 && matches!(page.text(l, i + 1), "at" | "in")
                };
                let after = places
                    .iter()
                    .find(|p| (p.0 > i && p.0 < to) || named_next(p));
                let before = places.iter().rev().find(|p| p.0 < i && p.0 >= from);
                resting.extend(after.or(before).map(|p| p.2));
            }
        }
        let compared = line.has_any(&["ahead", "behind"]);
        for (i, len, place) in places {
            marks.push((i, len));
            let told = matches!(page.text(l, i + len), "time" | "clocks" | "clock")
                || page
                    .tok(l, i + len - 1)
                    .is_some_and(|t| t.text.ends_with("'s"));
            if !compared && !told {
                visited.push(place);
            }
        }
        later |= !asks
            && (0..line.toks.len()).any(|i| {
                let second = matches!(page.tok(l, i).map(|t| &t.kind), Some(Kind::Ord(2)))
                    || page.text(l, i) == "onward";
                second && matches!(page.text(l, i + 1), "flight" | "leg" | "plane" | "stage")
            });
        for (i, len) in marks {
            page.mark(l, i, len);
        }
    }
    // A person named in the question is not a place with a time of its own.
    asked.retain(|p| links.iter().any(|(a, b, _)| a == p || b == p));
    asked.dedup();
    let ([target], Some(origin), Some(start)) = (asked.as_slice(), origin, start) else {
        return None;
    };
    // The place asked about is where the journey ends: not the start and
    // not a place where the traveller only waits.
    visited.retain(|p| links.iter().any(|(a, b, _)| a == p || b == p));
    visited.sort_unstable();
    visited.dedup();
    // Every stretch between two places must be told.
    if visited.len() > travels + 1 || (later && travels < 2) {
        return None;
    }
    if questions != 1 || *target == origin || resting.contains(target) || legs == 0 {
        return None;
    }
    let mut linked: Vec<usize> = links.iter().flat_map(|k| [k.0, k.1]).collect();
    linked.sort_unstable();
    linked.dedup();
    // One stretch from place to place and one wait at each place between:
    // more than that, and something was told twice.
    if legs + 3 > 2 * linked.len() {
        return None;
    }
    let size = i128::try_from(linked.len()).ok()?;
    page.counts(&[size, size - 1]);
    page.phrases(&[
        "whatever the season",
        "throughout the year",
        "all year round",
        "at all times",
        "after that",
        "after which",
    ]);
    // "Is unloaded there for 1 hour": whatever is done, the time passes.
    for l in 0..page.lines.len() {
        for i in 0..page.lines.get(l)?.toks.len() {
            let at = i + 1 + usize::from(matches!(page.text(l, i + 1), "there" | "here"));
            let lasting = page.text(l, at) == "for"
                && matches!(page.tok(l, at + 1).map(|t| &t.kind), Some(Kind::Span(_)));
            let done = page.text(l, i).ends_with("ed")
                && matches!(
                    page.text(l, i.wrapping_sub(1)),
                    "is" | "are" | "was" | "gets"
                );
            if done && lasting && !risky(page.text(l, i)) {
                page.mark(l, i, 1);
            }
        }
    }
    let leave = Leave {
        words: WORDS,
        strangers: true,
        kin: &[],
        echo: true,
        strict: false,
        early: &[],
    };
    page.settled(&leave).then_some(())?;
    // Each place's clocks relative to the start's, through the stated links.
    let mut shift: Vec<Option<Q>> = vec![None; all.len()];
    *shift.get_mut(origin)? = Some(Q::ZERO);
    for _ in 0..links.len() + 1 {
        for &(a, b, ahead) in &links {
            let (sa, sb) = (*shift.get(a)?, *shift.get(b)?);
            match (sa, sb) {
                (Some(x), Some(y)) => (x == y.plus(ahead)?).then_some(())?,
                (Some(x), None) => *shift.get_mut(b)? = Some(x.minus(ahead)?),
                (None, Some(y)) => *shift.get_mut(a)? = Some(y.plus(ahead)?),
                (None, None) => {}
            }
        }
    }
    let end = Q::int(start)?
        .plus(total)?
        .plus((*shift.get(*target)?)?)?
        .whole()?;
    let day = weekday_title(end.div_euclid(1440))?;
    Some(format!("{day} {}", hhmm(end.rem_euclid(1440))?))
}

/// Words that make the stated day and time the start of the journey.
const LEAVING: &[&str] = &[
    "leaves",
    "leave",
    "leaving",
    "left",
    "departs",
    "depart",
    "departing",
    "departed",
    "departure",
    "takes",
    "take",
    "took",
    "off",
    "starts",
    "start",
    "started",
    "begins",
    "began",
    "sets",
    "set",
    "flies",
    "fly",
    "flying",
    "heads",
    "sails",
    "sail",
    "sailing",
    "pulls",
    "out",
];

/// A day and time with no word of leaving beside them: "boards at 21:50".
pub(super) fn odd(page: &Page) -> bool {
    page.lines.iter().any(|line| {
        // "8 hours ahead throughout the autumn": not all the year.
        let whole = [
            "year", "season", "seasons", "journey", "trip", "week", "day", "period",
        ];
        let partial = (0..line.toks.len()).any(|i| {
            matches!(line.text(i), "throughout" | "during")
                && line.text(i + 1) == "the"
                && !whole.contains(&line.text(i + 2))
        });
        // "In the queue for 7 hours", "loses 7 hours": not time in the air.
        let astray = (0..line.toks.len()).any(|i| {
            let next =
                |k: usize| matches!(line.toks.get(i + k).map(|t| &t.kind), Some(Kind::Span(_)));
            let air = [
                "air",
                "sky",
                "plane",
                "way",
                "train",
                "aircraft",
                "ferry",
                "boat",
                "ship",
                "bus",
                "coach",
                "car",
                "helicopter",
            ];
            let ground = [
                "ground", "way", "tarmac", "plane", "train", "ferry", "boat", "ship", "bus",
                "coach", "island",
            ];
            matches!(
                line.text(i),
                "loses"
                    | "lose"
                    | "lost"
                    | "saves"
                    | "saved"
                    | "gains"
                    | "gained"
                    | "detour"
                    | "wastes"
                    | "costs"
            ) && !line.asks
                || (line.text(i) == "each" && line.text(i + 1) == "way")
                || (line.text(i) == "in"
                    && line.text(i + 1) == "the"
                    && line.text(i + 3) == "for"
                    && next(4)
                    && matches!(line.before(i), "is" | "was" | "are" | "be")
                    && !air.contains(&line.text(i + 2)))
                || (next(0)
                    && line.text(i + 1) == "in"
                    && line.text(i + 2) == "the"
                    && !air.contains(&line.text(i + 3))
                    && !ground.contains(&line.text(i + 3))
                    && !matches!(
                        line.text(i + 3),
                        "airport"
                            | "terminal"
                            | "lounge"
                            | "city"
                            | "transit"
                            | "middle"
                            | "port"
                            | "harbour"
                            | "station"
                    ))
                || (next(0)
                    && line.text(i + 1) == "on"
                    && line.text(i + 2) == "the"
                    && !ground.contains(&line.text(i + 3)))
        });
        // "The clocks are changed on the way".
        let changing = line.has_any(&["clocks", "clock"])
            && line.has_any(&["changed", "changes", "change", "moved", "altered"])
            && line.spans() == 0
            && !line.toks.iter().any(|t| {
                matches!(
                    t.text.as_str(),
                    "not" | "no" | "never" | "neither" | "nobody" | "none" | "without"
                ) || t.text.ends_with("n't")
            });
        partial
            || astray
            || changing && !line.asks
            || line.toks.iter().enumerate().any(|(i, t)| {
                matches!(t.kind, Kind::Clock(_))
                    && !around(line, i).iter().any(|w| LEAVING.contains(w))
            })
    })
}
