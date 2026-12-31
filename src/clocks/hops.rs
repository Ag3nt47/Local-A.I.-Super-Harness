//! Second reader for a chain of timetabled services with changes between
//! them: the earliest arrival for a traveller who starts at a given time.

use super::common::{hhmm, Form, Q};
use super::plain::{place_names, singular, Leave, Page};
use super::read::{named, Kind, Tok};
use super::vet::around;

pub(super) const CHANGES: &[&str] = &[
    "change",
    "changes",
    "changing",
    "transfer",
    "transfers",
    "transferring",
    "interchange",
    "walk",
    "walking",
    "walks",
    "switch",
    "switching",
    "connect",
    "connecting",
];
/// Words between a service's name and its route.
const LINKS: &[&str] = &[
    "from", "the", "a", "an", "go", "goes", "run", "runs", "leave", "leaves", "is", "are", "of",
    "out", "travel", "travels", "depart", "departs", "operate", "operates", "sail", "sails",
    "cross", "crosses", "then", "take", "i", "first", "and", "to", "which",
];
const TIMETABLE: &[&str] = &[
    "leave",
    "leaves",
    "depart",
    "departs",
    "departure",
    "departures",
    "first",
    "run",
    "runs",
    "start",
    "starts",
    "starting",
];
pub(super) const WORDS: &[&str] = &[
    "leave",
    "leaves",
    "leaving",
    "depart",
    "departs",
    "departing",
    "departure",
    "departures",
    "run",
    "runs",
    "running",
    "start",
    "starts",
    "starting",
    "ride",
    "journey",
    "crossing",
    "trip",
    "travel",
    "travels",
    "stop",
    "station",
    "terminal",
    "pier",
    "platform",
    "connection",
    "connections",
    "caught",
    "catch",
    "board",
    "boarded",
    "boarding",
    "ready",
    "reach",
    "reaches",
    "arrive",
    "arrives",
    "arrival",
    "earliest",
    "possible",
    "leg",
    "legs",
    "service",
    "services",
    "route",
    "traveller",
    "traveler",
    "passenger",
    "commuter",
    "interval",
    "intervals",
    "anything",
    "whose",
    "allow",
    "requires",
    "require",
    "departs",
    "departing",
    "lasts",
    "lasting",
    "vehicle",
    "vehicles",
    "there",
    "soonest",
    "early",
    "tomorrow",
    "today",
    "last",
    "next",
    "am",
    "be",
    "ready",
    "catches",
    "wants",
    "must",
    "timetable",
    "minute",
    "hour",
    "past",
    "off",
    "on",
    "able",
    "long",
    "provided",
    "turn",
    "go",
    "sail",
    "sails",
    "boat",
    "boats",
    "bus",
    "buses",
    "train",
    "trains",
    "tram",
    "trams",
    "ferry",
    "ferries",
    "coach",
    "coaches",
    "shuttle",
    "metro",
    "cable",
    "car",
    "funicular",
    "meaning",
    "onward",
    "onwards",
    "another",
    "left",
    "dock",
    "quay",
    "jetty",
    "wharf",
    "harbour",
    "berth",
    "halt",
    "depot",
    "stand",
    "stands",
    "standing",
    "followed",
    "follows",
    "quickly",
    "means",
    "duration",
    "hop",
    "jump",
    "due",
    "waiting",
    "waits",
    "person",
];

#[derive(Default, Clone, Debug)]
struct Leg {
    from: Option<usize>,
    to: Option<usize>,
    mode: Option<String>,
    first: Option<i128>,
    every: Option<Q>,
    past: Option<Vec<i128>>,
    ride: Option<Q>,
}

impl Leg {
    fn bare(&self) -> bool {
        self.first.is_none() && self.every.is_none() && self.past.is_none() && self.ride.is_none()
    }

    /// The first departure at or after a moment.
    fn next(&self, ready: i128) -> Option<i128> {
        match (self.first, self.every, &self.past) {
            (Some(first), Some(every), None) => {
                let gap = every.whole().filter(|g| *g > 0)?;
                let wait = (ready - first).max(0);
                Some(first + (wait + gap - 1) / gap * gap)
            }
            (None, None, Some(minutes)) => (0..=24)
                .flat_map(|h| minutes.iter().map(move |m| h * 60 + m))
                .filter(|t| *t >= ready)
                .min(),
            _ => None,
        }
    }
}

/// A run of up to two naming words that ends just before a token.
fn run_before(page: &Page, l: usize, at: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut k = at;
    while out.len() < 2 && k > 0 {
        k -= 1;
        let Some(tok) = page.tok(l, k).filter(|t| t.word() && !t.stop) else {
            break;
        };
        let text = tok.text.as_str();
        if text == "the" && out.is_empty() {
            continue;
        }
        if LINKS.contains(&text) || CHANGES.contains(&text) || tok.proper() {
            break;
        }
        out.insert(0, singular(text));
    }
    out
}

fn run_after(page: &Page, l: usize, at: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut k = at + 1;
    if page.text(l, k) == "the" {
        k += 1;
    }
    while out.len() < 2 {
        let Some(tok) = page.tok(l, k).filter(|t| t.word()) else {
            break;
        };
        let text = tok.text.as_str();
        if LINKS.contains(&text) || super::lexicon::SAFE.contains(&text) || tok.proper() {
            break;
        }
        out.push(singular(text));
        if tok.stop {
            break;
        }
        k += 1;
    }
    out
}

/// How long a change takes, the two services it joins and its place.
type Change = (Q, Option<(Vec<String>, Vec<String>)>, Option<usize>);

pub(super) fn hops(page: &mut Page) -> Option<String> {
    if page.form != Form::Clock {
        return None;
    }
    page.someday();
    page.labels(&[
        "leg", "stage", "step", "part", "route", "line", "service", "platform",
    ]);
    // "Last, a tram ...": the word only orders the telling.
    for l in 0..page.lines.len() {
        let opener = matches!(
            page.text(l, 0),
            "last" | "lastly" | "finally" | "first" | "next"
        );
        if opener && page.tok(l, 0).is_some_and(|t| t.stop) {
            page.mark(l, 0, 1);
        }
    }
    let timed = |k: &Kind| matches!(k, Kind::Past(_));
    let every = page.lines.iter().any(|l| {
        l.has_any(&["every", "intervals", "interval"]) || l.toks.iter().any(|t| timed(&t.kind))
    });
    if !every {
        return None;
    }
    let all = place_names(&page.lines);
    let mut legs: Vec<Leg> = Vec::new();
    // Each change: its length, the two services it joins, the place.
    let mut changes: Vec<Change> = Vec::new();
    let mut ready = None;
    // Where in the text the traveller is said to be ready.
    let mut stand = None;
    let mut ends: Vec<usize> = Vec::new();
    let mut overview: Vec<Vec<usize>> = Vec::new();
    let mut asked: Vec<usize> = Vec::new();
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        let n = line.toks.len();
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
        let kinds: Vec<Kind> = line.toks.iter().map(|t| t.kind.clone()).collect();
        let spans: Vec<usize> = (0..n)
            .filter(|i| matches!(kinds.get(*i), Some(Kind::Span(_))))
            .collect();
        let clocks: Vec<usize> = (0..n)
            .filter(|i| matches!(kinds.get(*i), Some(Kind::Clock(_))))
            .collect();
        let pasts: Vec<usize> = (0..n)
            .filter(|i| matches!(kinds.get(*i), Some(Kind::Past(_))))
            .collect();
        let data = !spans.is_empty() || !clocks.is_empty() || !pasts.is_empty();
        let mut marks: Vec<(usize, usize)> = places.iter().map(|p| (p.0, p.1)).collect();
        // A route: "from A to B", "A to B", or "a coach to B" with its times.
        let mut routed = false;
        for (k, p) in places.iter().enumerate() {
            let next = places.get(k + 1);
            let onto = |q: &&(usize, usize, usize)| {
                let after = p.0 + p.1;
                page.text(l, after) == "to"
                    && q.0 == after + 1 + usize::from(page.text(l, after + 1) == "the")
            };
            if let Some(q) = next.filter(onto) {
                let start = p.0 - usize::from(p.0 > 1 && page.text(l, p.0 - 1) == "the");
                let lead = start - usize::from(page.text(l, start.wrapping_sub(1)) == "from");
                // "The bus goes from A to B": the verb is not the service.
                let moves = [
                    "goes", "go", "runs", "run", "travels", "travel", "operates", "sails", "sail",
                ];
                let verb = usize::from(moves.contains(&page.text(l, lead.wrapping_sub(1))));
                let mode = run_before(page, l, lead - verb.min(lead)).pop();
                legs.push(Leg {
                    from: Some(p.2),
                    to: Some(q.2),
                    mode,
                    ..Leg::default()
                });
                routed = true;
            }
        }
        // "Buses depart Holm for Tarrant", "the bus between Holm and Tarrant".
        if let ([p, q], false) = (places.as_slice(), routed) {
            let lead = page.text(l, p.0.wrapping_sub(1));
            let link = page.text(l, p.0 + p.1);
            let close = q.0 == p.0 + p.1 + 1;
            let departs =
                link == "for" && matches!(lead, "depart" | "departs" | "leave" | "leaves");
            let joins = link == "and" && lead == "between";
            let mode = run_before(page, l, p.0.wrapping_sub(1)).pop();
            // "Coaches leave Holm at 07 past each hour and take 41 minutes to
            // reach Tarrant".
            let reaches = matches!(lead, "leave" | "leaves" | "depart" | "departs")
                && matches!(page.text(l, q.0.wrapping_sub(1)), "reach" | "to")
                && spans.len() + pasts.len() + clocks.len() > 1;
            if (close && (departs || joins) || reaches)
                && mode.is_some()
                && clocks.len() + pasts.len() > 0
            {
                legs.push(Leg {
                    from: Some(p.2),
                    to: Some(q.2),
                    mode,
                    ..Leg::default()
                });
                routed = true;
            }
        }
        // "From Holm a bus goes to Tarrant at ...".
        if let ([p, q], false) = (places.as_slice(), routed) {
            let moves = [
                "goes", "go", "runs", "run", "travels", "travel", "operates", "sails", "sail",
                "leaves", "leave",
            ];
            let to = q.0.wrapping_sub(1);
            let verb = usize::from(moves.contains(&page.text(l, to.wrapping_sub(1))));
            let mode = run_before(page, l, to.wrapping_sub(verb)).pop();
            let straight = page.text(l, to) == "to"
                && p.0
                    .checked_sub(1)
                    .is_some_and(|k| page.text(l, k) == "from");
            if straight && mode.is_some() && clocks.len() + pasts.len() > 0 {
                legs.push(Leg {
                    from: Some(p.2),
                    to: Some(q.2),
                    mode,
                    ..Leg::default()
                });
                routed = true;
            }
        }
        if let ([p], false, true) = (places.as_slice(), routed, data) {
            let mode = run_before(page, l, p.0.wrapping_sub(1)).pop();
            if page.text(l, p.0.wrapping_sub(1)) == "to"
                && mode.is_some()
                && clocks.len() + pasts.len() > 0
            {
                legs.push(Leg {
                    to: Some(p.2),
                    mode,
                    ..Leg::default()
                });
                routed = true;
            }
        }
        // The pairs of services a sentence about changing names.
        let mut pairs: Vec<(Vec<String>, Vec<String>)> = Vec::new();
        for i in 0..n {
            if page.text(l, i) != "to" {
                continue;
            }
            // "From the bus to the train": the article is no part of a name.
            let article = matches!(page.text(l, i + 1), "the" | "a" | "my" | "that");
            let (a, b) = (
                run_before(page, l, i),
                run_after(page, l, i + usize::from(article)),
            );
            let known = |run: &Vec<String>| {
                run.iter()
                    .any(|w| legs.iter().any(|leg| leg.mode.as_ref() == Some(w)))
            };
            let halt = [
                "platform", "stop", "station", "quay", "pier", "dock", "harbour", "terminal",
            ];
            if known(&a) && known(&b) {
                pairs.push((a, b));
            } else if known(&a)
                && b.iter().any(|w| halt.contains(&w.as_str()))
                && !spans.is_empty()
                && !routed
            {
                // "From the bus to the platform": to whatever leaves there.
                pairs.push((a, Vec::new()));
            }
        }
        // "6 minutes to change to the train and 4 to change to the tram".
        if pairs.is_empty() && spans.len() > 1 && line.has_any(CHANGES) {
            for i in 1..n {
                let article = matches!(page.text(l, i + 1), "the" | "a" | "my" | "that");
                let run = run_after(page, l, i + usize::from(article));
                let service = run
                    .iter()
                    .any(|w| legs.iter().any(|leg| leg.mode.as_ref() == Some(w)));
                if page.text(l, i) == "to" && CHANGES.contains(&page.text(l, i - 1)) && service {
                    pairs.push((Vec::new(), run));
                }
            }
        }
        let changing = line.has_any(CHANGES) || !pairs.is_empty();
        // "Transfer time: 8 minutes at Keld, 11 minutes at Thornby".
        let sited: Vec<usize> = spans
            .iter()
            .filter_map(|s| {
                places
                    .iter()
                    .find(|p| p.0 == s + 2 && matches!(page.text(l, s + 1), "at" | "in"))
            })
            .map(|p| p.2)
            .collect();
        if changing
            && !routed
            && pairs.is_empty()
            && clocks.is_empty()
            && pasts.is_empty()
            && spans.len() > 1
            && sited.len() == spans.len()
            && places.len() == spans.len()
        {
            for (at, place) in spans.iter().zip(sited) {
                let Some(Kind::Span(q)) = kinds.get(*at) else {
                    return None;
                };
                changes.push((*q, None, Some(place)));
                marks.push((*at, 1));
            }
            marks.extend(
                (0..n)
                    .filter(|i| page.text(l, *i) == "minimum")
                    .map(|i| (i, 1)),
            );
            marks.extend(
                (0..n)
                    .filter(|i| CHANGES.contains(&page.text(l, *i)))
                    .map(|i| (i, 1)),
            );
        } else if !spans.is_empty() && clocks.is_empty() && pasts.is_empty() && changing && !routed
        {
            let bound = pairs.len() == spans.len();
            if !bound && !(pairs.is_empty() && spans.len() == 1) {
                return None;
            }
            for (k, at) in spans.iter().enumerate() {
                let Some(Kind::Span(q)) = kinds.get(*at) else {
                    return None;
                };
                let place = match places.as_slice() {
                    [p] => Some(p.2),
                    [] => None,
                    _ => return None,
                };
                changes.push((*q, pairs.get(k).cloned().filter(|_| bound), place));
                marks.push((*at, 1));
            }
            for i in 0..n {
                let text = page.text(l, i);
                let service = legs
                    .iter()
                    .any(|leg| leg.mode.as_deref() == Some(&singular(text)));
                if CHANGES.contains(&text) || service || text == "minimum" {
                    marks.push((i, 1));
                }
            }
        } else if let ([at], true, true) = (clocks.as_slice(), spans.is_empty(), pasts.is_empty()) {
            // A time with no timetable around it: when the traveller is ready.
            let (from, to) = page.clause(l, *at);
            let listed = (from..to).any(|k| {
                // "May board any departure": the rule, not a timetable.
                let rule = k > 0 && matches!(page.text(l, k - 1), "any" | "a" | "every" | "each");
                TIMETABLE.contains(&page.text(l, k)) && !rule
            });
            let Some(Kind::Clock(m)) = kinds.get(*at) else {
                return None;
            };
            // "Will be past the bus stop at 07:50".
            let beyond = (from..to)
                .any(|k| matches!(page.text(l, k), "past" | "beyond" | "behind" | "outside"));
            if listed || beyond || ready.replace(*m).is_some() {
                return None;
            }
            marks.push((*at, 1));
            let to = if line.asks { to } else { n };
            let here = places
                .iter()
                .find(|p| !line.asks || (from..to).contains(&p.0));
            stand = Some((l, from, to, here.map(|p| p.2)));
            ends.extend(places.iter().map(|p| p.2));
            if let Some(k) = (from..to).find(|k| page.text(l, *k) == "if") {
                marks.push((k, 1));
            }
        } else if data {
            // Times and lengths of the service spoken of last.
            // "The buses start at 06:10 ...", told after the whole route.
            let named = |g: &Leg| {
                let mode = g.mode.as_deref();
                g.first.is_none()
                    && g.past.is_none()
                    && (0..n).any(|i| Some(singular(page.text(l, i)).as_str()) == mode)
            };
            let mut fit = (0..legs.len()).filter(|k| legs.get(*k).is_some_and(named));
            let at = match (fit.next(), fit.next()) {
                (Some(k), None) if !routed => k,
                _ => legs.len().checked_sub(1)?,
            };
            let leg = legs.get_mut(at)?;
            // "The trip back", "once took", "the buses stop at 06:10": not
            // the service the question is about, or its end.
            let astray = (0..n).any(|i| {
                let (last, word) = (page.text(l, i.wrapping_sub(1)), page.text(l, i));
                let ends = matches!(
                    word,
                    "stops"
                        | "stopped"
                        | "end"
                        | "ends"
                        | "ended"
                        | "finish"
                        | "finishes"
                        | "cease"
                        | "ceases"
                        | "close"
                        | "closes"
                ) || (word == "stop" && last.ends_with('s'));
                (word == "back" && page.text(l, i + 1) != "to")
                    || (word == "once"
                        && !matches!(page.text(l, i + 1), "every" | "an" | "per" | "each"))
                    || (ends
                        && page.text(l, i + 1) == "at"
                        && page.tok(l, i).is_some_and(|t| !t.cap && !t.stop))
            });
            if astray {
                return None;
            }
            for i in 0..n {
                match kinds.get(i)? {
                    Kind::Clock(m) => {
                        if leg.first.replace(*m).is_some() {
                            return None;
                        }
                    }
                    Kind::Past(minutes) => {
                        if leg.past.replace(minutes.clone()).is_some() {
                            return None;
                        }
                    }
                    Kind::Span(q) => {
                        let before = page.text(l, i.wrapping_sub(1));
                        let after = page.text(l, i + 1);
                        let headway = matches!(before, "every" | "each")
                            || (before == "of"
                                && matches!(
                                    page.text(l, i.wrapping_sub(2)),
                                    "interval" | "intervals"
                                ))
                            || matches!(after, "intervals" | "interval" | "apart");
                        let slot = if headway {
                            &mut leg.every
                        } else {
                            &mut leg.ride
                        };
                        if slot.replace(*q).is_some() {
                            return None;
                        }
                    }
                    _ => continue,
                }
                marks.push((i, 1));
            }
        } else if !routed && places.len() >= 3 && !line.asks {
            // "Route: A -> B -> C -> D": the whole chain, checked below.
            overview.push(places.iter().map(|p| p.2).collect());
        } else if !routed {
            ends.extend(places.iter().map(|p| p.2));
        }
        if line.asks || matches!(page.text(l, 0), "find" | "calculate" | "determine") {
            asked.extend(places.iter().map(|p| p.2));
        }
        // "Leg 2" is a label.
        for i in 0..n {
            let label = matches!(page.text(l, i), "leg" | "stage" | "step" | "part")
                && matches!(kinds.get(i + 1), Some(Kind::Num(_)));
            if label {
                marks.push((i + 1, 1));
            }
            let service = legs
                .iter()
                .any(|leg| leg.mode.as_deref() == Some(&singular(page.text(l, i))));
            if service {
                marks.push((i, 1));
            }
        }
        for (i, len) in marks {
            page.mark(l, i, len);
        }
    }
    // A route with no times is the whole journey, not a service.
    let whole: Vec<Leg> = legs.iter().filter(|g| g.bare()).cloned().collect();
    legs.retain(|g| !g.bare());
    let last = legs.len().checked_sub(1)?;
    if legs.len() > 8 || changes.len() != last {
        return None;
    }
    // Services that all say where they go need no route told in order.
    let explicit = legs.iter().all(|g| g.from.is_some() && g.to.is_some());
    for k in 1..legs.len() {
        let before = legs.get(k - 1)?.to;
        let leg = legs.get_mut(k)?;
        match leg.from {
            Some(from) => (Some(from) == before).then_some(())?,
            None => leg.from = before,
        }
    }
    let target = legs.get(last)?.to?;
    // Where the traveller starts, when the first service does not say:
    // the one other place the journey as a whole is tied to.
    ends.extend(whole.iter().filter_map(|g| g.from));
    let origin = match legs.first()?.from {
        Some(from) => from,
        None => *ends.iter().find(|p| **p != target)?,
    };
    let told = ends.iter().filter(|p| **p == origin).count() > 0;
    boards_first(page, &legs, stand?, (origin, told)).then_some(())?;
    let mut chain = vec![origin];
    chain.extend(legs.iter().filter_map(|g| g.to));
    if overview
        .iter()
        .any(|route| *route != chain && !(explicit && route.iter().all(|p| chain.contains(p))))
    {
        return None;
    }
    let passed = |p: usize| legs.iter().skip(1).any(|g| g.from == Some(p));
    if whole.iter().any(|g| g.to != Some(target))
        || ends.iter().any(|p| *p != origin && *p != target)
        || !(asked.is_empty() || asked.contains(&target))
        || asked.iter().any(|p| *p != target && *p != origin)
        || origin == target
        || passed(origin)
    {
        return None;
    }
    // Each change belongs between two services that follow one another.
    let mut waits: Vec<Option<Q>> = vec![None; last];
    for (k, (length, pair, place)) in changes.iter().enumerate() {
        let slot = match (pair, place) {
            (Some((a, b)), _) => {
                let fits = |leg: Option<&Leg>, run: &Vec<String>| {
                    run.is_empty()
                        || leg
                            .and_then(|g| g.mode.as_ref())
                            .is_some_and(|m| run.contains(m))
                };
                let mut found =
                    (0..last).filter(|i| fits(legs.get(*i), a) && fits(legs.get(i + 1), b));
                let slot = found.next()?;
                found.next().is_none().then_some(())?;
                slot
            }
            (None, Some(place)) => {
                (0..last).find(|i| legs.get(*i).and_then(|g| g.to) == Some(*place))?
            }
            (None, None) => (last == 1).then_some(k)?,
        };
        let slot = waits.get_mut(slot)?;
        if slot.replace(*length).is_some() {
            return None;
        }
    }
    let size = i128::try_from(legs.len()).ok()?;
    page.counts(&[size, size + 1]);
    page.phrases(&[
        "at or before",
        "at or after",
        "or later",
        "or earlier",
        "or before",
        "not earlier than",
        "no earlier than",
        "not later than",
        "no later than",
        "after that",
        "after it",
        "how early can",
        "how soon can",
        "exact minute",
        "very minute",
        "same minute",
        "as early as you can",
        "as early as i can",
        "as early as possible",
        "as soon as possible",
        "as soon as you can",
        "as soon as i can",
        "after the first",
        "after the first one",
        "after this time",
        "as early as possible",
        "as early as i can",
        "as soon as possible",
        "as soon as i can",
    ]);
    // "... is caught if you are ready at or before its departure".
    for l in 0..page.lines.len() {
        let row = page.lines.get(l)?;
        let rule = (0..row.toks.len()).any(|i| {
            page.marked(l, i) && matches!(page.text(l, i), "or" | "earlier" | "later" | "before")
        });
        let free = row.toks.iter().all(|t| t.word());
        // "If something leaves exactly when I'm ready I can still catch it."
        let catching = row.has_any(&["catch", "board", "caught", "make", "hop", "jump"])
            && row.has_any(&["ready", "exactly", "just", "minute", "moment"]);
        for i in 0..row.toks.len() {
            let (a, b) = page.clause(l, i);
            let apart = (a..b).all(|k| page.tok(l, k).is_some_and(|t| t.word()));
            if (rule || catching) && (free || apart) && matches!(page.text(l, i), "if" | "provided")
            {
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
    let mut now = ready?;
    for (k, leg) in legs.iter().enumerate() {
        let ride = leg.ride?.whole().filter(|r| *r > 0)?;
        now = leg.next(now)?.checked_add(ride)?;
        if k < last {
            now += waits
                .get(k)
                .copied()
                .flatten()?
                .whole()
                .filter(|w| *w >= 0)?;
        }
    }
    hhmm(now)
}

/// Whether the traveller is ready where the first service leaves: at the place
/// it leaves from, or at its stop. "If you reach the tram stop at 11:00" with
/// a tram that comes last starts the journey in the middle.
fn boards_first(
    page: &Page,
    legs: &[Leg],
    stand: (usize, usize, usize, Option<usize>),
    origin: (usize, bool),
) -> bool {
    const HALTS: &[&str] = &[
        "stop", "station", "terminal", "pier", "quay", "dock", "harbour", "stand", "platform",
        "berth", "wharf", "jetty", "port",
    ];
    let (l, from, to, here) = stand;
    let halt = (from..to).find(|i| {
        let named = page.tok(l, *i).is_some_and(|t| t.proper());
        !named && HALTS.contains(&page.text(l, *i))
    });
    let mode = |leg: &Leg| {
        halt.zip(leg.mode.as_deref()).is_some_and(|(at, mode)| {
            (1..=2).any(|k| {
                at.checked_sub(k)
                    .is_some_and(|i| singular(page.text(l, i)) == mode)
            })
        })
    };
    if legs.iter().skip(1).any(mode) {
        return false;
    }
    match here {
        Some(place) => place == origin.0,
        None => legs.first().is_some_and(mode) || (halt.is_none() && origin.1),
    }
}

/// "If you leave the stop at 08:00": leaving is not arriving there.
pub(super) fn odd(page: &Page) -> bool {
    page.lines.iter().any(|line| {
        // "You go by taxi": not by the services told.
        let instead =
            |i: usize| matches!(line.text(i), "go" | "goes" | "went") && line.text(i + 1) == "by";
        if !line.asks && line.spans() == 0 && (0..line.toks.len()).any(instead) {
            return true;
        }
        // "Which arrives at 5 and 35 minutes past": told from the wrong end.
        let from =
            |w: &str| matches!(w, "it" | "that" | "which" | "and") || super::SERVICES.contains(&w);
        let ending = |i: usize| {
            matches!(line.text(i), "arrives" | "arriving" | "arrive") && from(line.before(i))
        };
        if !line.asks && (1..line.toks.len()).any(ending) {
            return true;
        }
        // "On weekdays": a timetable for some days only.
        if line.has_any(&[
            "weekday",
            "weekdays",
            "weekend",
            "weekends",
            "holiday",
            "holidays",
            "sundays",
            "saturdays",
        ]) {
            return true;
        }
        // "The usual time", "the cheapest": not the earliest arrival.
        if line.has_any(&[
            "usual", "usually", "cheapest", "cheap", "latest", "slowest", "typical", "loses",
            "lose", "saves", "gains",
        ]) {
            return true;
        }
        // "Anything that leaves at or before the time I'm ready" is gone.
        let missed = (0..line.toks.len()).any(|i| {
            let goes = matches!(
                line.text(i),
                "leaves" | "leave" | "leaving" | "departs" | "depart" | "departing" | "departure"
            );
            goes && line.text(i + 1) == "at"
                && line.text(i + 2) == "or"
                && line.text(i + 3) == "before"
                || line.text(i) == "at"
                    && line.text(i + 1) == "or"
                    && line.text(i + 2) == "after"
                    && (i + 3..line.toks.len())
                        .any(|k| matches!(line.text(k), "leaves" | "departs" | "departure"))
                    && !(0..i).any(|k| {
                        matches!(
                            line.text(k),
                            "leaves"
                                | "leaving"
                                | "departs"
                                | "departing"
                                | "departure"
                                | "leave"
                                | "depart"
                                | "one"
                                | "service"
                        )
                    })
        });
        if missed {
            return true;
        }
        // "Leaves at 07:10 on request".
        if line.has_any(&["request", "demand", "booking", "notice"]) {
            return true;
        }
        // "The queue takes 21 minutes", "the detour": not the ride itself.
        let lasting = |i: usize| {
            let who = line.toks.get(i);
            matches!(
                line.text(i + 1),
                "takes" | "lasts" | "took" | "lasted" | "is" | "takes about"
            ) && matches!(line.toks.get(i + 2).map(|t| &t.kind), Some(Kind::Span(_)))
                && who.is_some_and(|t| {
                    t.word()
                        && !t.cap
                        && matches!(
                            t.text.as_str(),
                            "queue"
                                | "return"
                                | "repair"
                                | "detour"
                                | "wait"
                                | "delay"
                                | "break"
                                | "check"
                                | "loading"
                                | "boarding"
                                | "cleaning"
                        )
                })
        };
        if (0..line.toks.len()).any(lasting) {
            return true;
        }
        // "The earliest time you can leave Dale" is not an arrival.
        let sought = line.toks.iter().skip_while(|t| t.text != "earliest");
        let going = |t: &&Tok| matches!(t.text.as_str(), "leave" | "depart" | "leaves" | "departs");
        let there = |t: &&Tok| {
            matches!(
                t.text.as_str(),
                "arrive" | "reach" | "get" | "arrival" | "be" | "reaches" | "arrives" | "gets"
            )
        };
        let first = sought.into_iter().find(|t| going(t) || there(t));
        line.asks && first.as_ref().is_some_and(going)
            || line.toks.iter().enumerate().any(|(i, t)| {
                let words = if matches!(t.kind, Kind::Clock(_)) {
                    around(line, i)
                } else {
                    Vec::new()
                };
                words.windows(2).any(|w| {
                    matches!(
                        w,
                        [
                            "i" | "you" | "we" | "he" | "she" | "they",
                            "leave" | "leaves" | "left"
                        ]
                    )
                })
            })
    })
}
