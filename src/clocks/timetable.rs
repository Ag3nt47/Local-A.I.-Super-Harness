//! A chain of timetabled services with changes between them.

use super::common::{hhmm, Form, Q};
use super::read::{
    grounded, named, names, risky, scan, timed, Item, Kind, Line, Problem, Val, EVERYDAY,
};

enum Times {
    /// First departure and the gap between departures, in minutes.
    Every(i128, i128),
    /// Minutes past each hour.
    Past(Vec<i128>),
}

struct Service {
    from: usize,
    to: usize,
    times: Times,
    ride: Option<Q>,
}

impl Service {
    /// The first departure at or after a whole minute of the day.
    fn next(&self, ready: i128) -> Option<i128> {
        let leaves = match &self.times {
            Times::Every(first, gap) => {
                let waited = (ready - first).max(0);
                first + (waited + gap - 1).div_euclid(*gap) * gap
            }
            Times::Past(minutes) => (ready..ready + 60).find(|t| minutes.contains(&(t % 60)))?,
        };
        (leaves < 1440).then_some(leaves)
    }
}

const ROLES: &[(&str, char)] = &[
    ("after that", ' '),
    ("thereafter", ' '),
    ("afterwards", ' '),
    ("from then on", ' '),
    ("after the first", ' '),
    ("one another", ' '),
];

const CHANGING: &[&str] = &[
    "change",
    "changes",
    "changing",
    "transfer",
    "transfers",
    "transferring",
    "switch",
    "switching",
    "interchange",
    "connection",
    "connections",
    "connecting",
];
const RIDING: &[&str] = &[
    "take", "takes", "lasts", "last", "ride", "crossing", "journey", "trip", "run", "leg",
];

/// The singular of a vehicle word: "ferries" and "ferry" are one service.
fn singular(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies") {
        return format!("{stem}y");
    }
    let hissing = ["ses", "xes", "ches", "shes"]
        .iter()
        .any(|end| word.ends_with(end));
    let cut = if hissing {
        2
    } else {
        usize::from(word.ends_with('s') && !word.ends_with("ss"))
    };
    word.get(..word.len() - cut).unwrap_or(word).to_string()
}

struct Net {
    places: Vec<Vec<String>>,
    /// The singular vehicle word of each service, in the order they are given.
    vehicles: Vec<String>,
    services: Vec<Service>,
    changes: Vec<(usize, usize, Q)>,
    every_change: Option<Q>,
    ties: bool,
    begin: Option<(usize, i128)>,
    goal: Option<usize>,
    /// Where the traveller is said to be heading, before the question.
    wanted: Option<usize>,
    /// The traveller's name, when the story gives one.
    traveller: Option<String>,
}

impl Net {
    fn scan(&self, line: &Line) -> super::read::Scan {
        scan(line, ROLES, |at| {
            if let Some((index, len)) = named(line, at, &self.places) {
                return Some(('P', len, Val::N(i128::try_from(index).ok()?)));
            }
            let tok = line.toks.get(at)?;
            let name = tok.text.strip_suffix("'s").unwrap_or(&tok.text);
            if tok.cap && self.traveller.as_deref() == Some(name) {
                return Some((' ', 1, Val::None));
            }
            if let Kind::Ord(n) = tok.kind {
                // "The second is a train ..." counts off the services, and
                // "the first at 06:30" is the first departure.
                let counts = usize::try_from(n).ok() == Some(self.services.len() + 1);
                let opening = at <= 1 && counts && scheduled(line, &self.places);
                if opening || (n == 1 && line.text(at + 1) == "at") {
                    return Some((' ', 1, Val::None));
                }
            }
            if tok.word() {
                let one = singular(&tok.text);
                if let Some(index) = self
                    .vehicles
                    .iter()
                    .position(|v| *v == one || *v == tok.text)
                {
                    return Some(('V', 1, Val::N(i128::try_from(index).ok()?)));
                }
            }
            // "every 25 minutes", "every hour".
            if matches!(tok.text.as_str(), "every" | "each") {
                match line.toks.get(at + 1).map(|t| (&t.kind, t.text.as_str())) {
                    Some((Kind::Span(q), _)) => return Some(('e', 2, Val::Q(*q))),
                    Some((Kind::Word, "hour")) => return Some(('e', 2, Val::N(60))),
                    _ => {}
                }
            }
            timed(line, at)
        })
    }

    /// "Buses from Ashby to Brill leave at 07:05 and every 25 minutes, and take 40 minutes."
    fn service(&mut self, line: &Line, items: &[Item], index: usize) -> Option<()> {
        let pick = |kind: char| items.iter().find(|m| m.kind == kind);
        let (mut from, mut to) = (None, None);
        for place in items.iter().filter(|m| m.kind == 'P') {
            let slot = match line.before(place.at) {
                "from" | "leave" | "leaves" | "depart" | "departs" => &mut from,
                "to" | "for" | "towards" | "toward" => &mut to,
                _ => return None,
            };
            // A place may be named twice: "from Hythe ..., which leaves Hythe at".
            let index = place.index()?;
            if slot.is_some_and(|p| p != index) {
                return None;
            }
            *slot = Some(index);
        }
        let (from, to) = (from?, to?);
        let times = match (pick('@').or(pick('<')), pick('e'), pick('h')) {
            (Some(first), Some(gap), None) => {
                let gap = gap.q()?.whole().filter(|g| (1..=1440).contains(g))?;
                Times::Every(first.n()?, gap)
            }
            (
                None,
                None,
                Some(Item {
                    val: Val::List(minutes),
                    ..
                }),
            ) => Times::Past(minutes.clone()),
            _ => return None,
        };
        let ride = match pick('d') {
            Some(ride) => Some(ride.q().filter(|q| q.positive())?),
            None => None,
        };
        let fresh = self.services.iter().all(|v| v.from != from && v.to != to);
        if !fresh || from == to || self.services.len() != index {
            return None;
        }
        self.services.push(Service {
            from,
            to,
            times,
            ride,
        });
        Some(())
    }
}

/// Whether a sentence says that a service leaving at the very minute you
/// are ready can still be caught.
fn inclusive(line: &Line) -> bool {
    let mut text = String::new();
    let mut starts = Vec::new();
    for tok in &line.toks {
        starts.push(text.len());
        text.push_str(&tok.text);
        text.push(' ');
    }
    let rule = re!(
        r"\b(?:at|on) or before (?:its|the|that|their|it|a|an|any|each)\b|\bor later\b|\b(?:no|not) later than (?:its|the|that|their|it|a|an|any|each)\b|\b(?:exact|same|very) (?:minute|moment|time|instant)\b|\bat the (?:minute|moment|instant|time) (?:that )?you are ready\b|\bat or after the (?:minute|moment|instant|time) you\b"
    );
    let spans: Vec<(usize, usize)> = rule
        .find_iter(&text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let ready = line.has_any(&["ready", "arrive", "there", "waiting"]);
    // Outside the phrase itself no word may deny or limit.
    let plain = line.toks.iter().zip(&starts).all(|(tok, at)| {
        let covered = spans.iter().any(|(from, to)| from <= at && at < to);
        tok.word() && (covered || !risky(&tok.text) || matches!(tok.text.as_str(), "if" | "when"))
    });
    !spans.is_empty() && ready && plain && !re!(r"\b(?:strictly|cannot|too)\b").is_match(&text)
}

/// A service is told by two places and a timetable.
fn scheduled(line: &Line, places: &[Vec<String>]) -> bool {
    let ends = (0..line.toks.len())
        .filter(|i| named(line, *i, places).is_some())
        .count();
    let table = line.toks.iter().any(|t| matches!(t.kind, Kind::Past(_)))
        || (line.clocks() == 1 && line.has_any(&["every", "each"]));
    ends >= 2 && table && !line.asks
}

/// The earliest arrival at the end of a chain of connecting services.
pub(super) fn connections(problem: &Problem) -> Option<String> {
    let soonest = |l: &Line| l.asks && l.has_any(&["earliest", "soonest"]);
    if problem.form != Form::Clock || !problem.lines.iter().any(soonest) {
        return None;
    }
    // "Each change takes 6 minutes, and a connection is made if ..." is two
    // statements; the rule about ties is read on its own.
    let mut lines: Vec<Line> = Vec::new();
    for line in &problem.lines {
        let span = |i: &usize| matches!(line.toks.get(*i).map(|t| &t.kind), Some(Kind::Span(_)));
        let cut = (0..line.toks.len())
            .rev()
            .find(span)
            .filter(|i| line.text(i + 1) == "and");
        let tail = cut.and_then(|i| line.toks.get(i + 2..)).map(|toks| Line {
            toks: toks.to_vec(),
            asks: false,
        });
        match (cut, tail) {
            (Some(cut), Some(tail)) if !line.asks && inclusive(&tail) => {
                lines.push(Line {
                    toks: line.toks.get(..=cut)?.to_vec(),
                    asks: false,
                });
                lines.push(tail);
            }
            _ => lines.push(Line {
                toks: line.toks.clone(),
                asks: line.asks,
            }),
        }
    }
    let lines = &lines;
    let mut places = names(lines, None);
    // A name no service runs to or from is the traveller's, not a place.
    let served = |name: &Vec<String>| {
        let timetabled = |l: &&Line| scheduled(l, &places);
        let here =
            |l: &Line| (0..l.toks.len()).any(|i| named(l, i, std::slice::from_ref(name)).is_some());
        lines.iter().filter(timetabled).any(here)
    };
    let strangers: Vec<Vec<String>> = places.iter().filter(|n| !served(n)).cloned().collect();
    let traveller = match strangers.as_slice() {
        [] => None,
        [name] if name.len() == 1 => name.first().cloned(),
        _ => return None,
    };
    places.retain(|name| !strangers.contains(name));
    let mut vehicles = Vec::new();
    // The first word of a service that is not an everyday one is its vehicle.
    for line in lines.iter().filter(|l| scheduled(l, &places)) {
        let word = line.toks.iter().enumerate().find(|(i, t)| {
            t.word()
                && !EVERYDAY.contains(&t.text.as_str())
                && named(line, *i, &places).is_none()
                && !t.proper()
        })?;
        if risky(&word.1.text) {
            return None;
        }
        vehicles.push(singular(&word.1.text));
    }
    let distinct = vehicles
        .iter()
        .enumerate()
        .all(|(i, v)| !vehicles.iter().skip(i + 1).any(|w| w == v));
    if !(1..=8).contains(&vehicles.len()) || !distinct || !(2..=9).contains(&places.len()) {
        return None;
    }
    let mut net = Net {
        places,
        vehicles,
        services: Vec::new(),
        changes: Vec::new(),
        every_change: None,
        ties: false,
        begin: None,
        goal: None,
        wanted: None,
        traveller,
    };
    let mut defined = 0;
    // "The tram stop": the service the traveller waits for, when it is named.
    let mut boarding = None;
    let mut rides = None;
    for (index, line) in lines.iter().enumerate() {
        let found = net.scan(line);
        // A first departure may be given as "from 05:00".
        let shape: String = found.shape.replace('<', "@");
        let bare: String = shape.chars().filter(|c| *c != 'V').collect();
        let mut sorted: Vec<char> = bare.chars().collect();
        sorted.sort_unstable();
        let sorted: String = sorted.into_iter().collect();
        if bare.is_empty() && !line.asks && inclusive(line) {
            net.ties = true;
            continue;
        }
        // Any other plain remark about catching a service leaves ties
        // undecided: an arrival on the very minute is then not answered.
        let catching = [
            "connection",
            "connections",
            "board",
            "catch",
            "caught",
            "ready",
            "boarded",
        ];
        let remark = bare.is_empty() && !line.asks && line.has_any(&catching);
        if remark && found.safe(line, &["if", "before", "later", "when", "after"]) {
            continue;
        }
        let starting = re!(r"^V?PV?@(?:P)?$").is_match(&shape);
        let vouched: &[&str] = if starting { &["if"] } else { &[] };
        found.safe(line, vouched).then_some(())?;
        if scheduled(line, &net.places) {
            // A timetable that holds only on some days is not read.
            if line.has_any(&["weekdays", "weekday", "daily", "nightly"]) {
                return None;
            }
            let sorted = sorted.replace("PPP", "PP");
            matches!(sorted.as_str(), "@PPe" | "@PPde" | "PPh" | "PPdh").then_some(())?;
            net.service(line, &found.items, defined)?;
            defined += 1;
        } else if line.asks || starting {
            // After the starting time only the place to reach may be named.
            let goals = match line.asks {
                true => re!(r"^(?:V?PV?@)?(P)$").captures(&shape)?,
                false => re!(r"^V?PV?@(P)?$").captures(&shape)?,
            };
            if !line.asks && goals.get(1).is_some() {
                // "... and wants to get to Coln": the question must agree.
                let wish = found.items.last()?;
                (line.before(wish.at) == "to" && net.wanted.is_none()).then_some(())?;
                net.wanted = wish.index();
            }
            let at = |kind: char| found.items.iter().find(|m| m.kind == kind);
            if bare.contains('@') {
                if net.begin.is_some() {
                    return None;
                }
                boarding = at('V').and_then(Item::index);
                net.begin = Some((at('P')?.index()?, at('@')?.n()?));
            }
            if line.asks {
                let vouched = [
                    "earliest", "soonest", "arrive", "reach", "possible", "arrival", "starting",
                    "leaving", "if", "stop", "station", "terminal", "pier", "quay", "stand",
                    "dock", "platform", "harbour", "turn", "be", "show", "set", "off",
                ];
                let wh = line.has_any(&["what", "when"]);
                if net.goal.is_some()
                    || !wh
                    || !soonest(line)
                    || !grounded(lines, line, &found, &vouched)
                {
                    return None;
                }
                goals.get(1)?;
                let goal = found.items.last()?;
                matches!(
                    line.before(goal.at),
                    "to" | "in" | "at" | "into" | "reach" | "reaching"
                )
                .then_some(())?;
                net.goal = goal.index();
            }
        } else if re!(r"^(?:VVd)+$").is_match(&shape) || re!(r"^(?:dVV)+$").is_match(&shape) {
            // "from the bus to the ferry": the little words give the direction.
            let lead = |at: usize| match line.before(at) {
                "the" | "a" | "an" => at.checked_sub(2).map_or("", |i| line.text(i)),
                word => word,
            };
            for part in found.items.chunks(3) {
                let ends: Vec<&Item> = part.iter().filter(|m| m.kind == 'V').collect();
                let [one, other] = ends.as_slice() else {
                    return None;
                };
                let (a, b) = match (lead(one.at), lead(other.at)) {
                    ("to" | "onto" | "into", "from") => (other.index()?, one.index()?),
                    ("to" | "onto" | "into", _) => return None,
                    (_, "to" | "onto" | "into" | "and") => (one.index()?, other.index()?),
                    _ => return None,
                };
                let (a, b) = (&a, &b);
                let minutes = part.iter().find(|m| m.kind == 'd')?.q()?;
                if net.changes.iter().any(|x| (x.0, x.1) == (*a, *b)) || a == b {
                    return None;
                }
                net.changes.push((*a, *b, minutes));
            }
        } else if bare == "d" && line.has_any(CHANGING) {
            if net.every_change.is_some() || shape != "d" {
                return None;
            }
            net.every_change = found.get(0)?.q();
        } else if bare == "d" && line.has_any(RIDING) {
            // "the ride takes 35 minutes" belongs to the service just given.
            let who = match found.items.iter().find(|m| m.kind == 'V') {
                Some(vehicle) => vehicle.index()?,
                None => net.services.len().checked_sub(1)?,
            };
            let slot = &mut net.services.get_mut(who)?.ride;
            if slot.is_some() {
                return None;
            }
            *slot = found
                .items
                .iter()
                .find(|m| m.kind == 'd')?
                .q()
                .filter(|q| q.positive());
        } else {
            // An opening sentence may name the ends and count the rides.
            let opening = index == 0 && re!(r"^[PV]*#?[PV]*$").is_match(&shape);
            opening.then_some(())?;
            if let Some(count) = found.items.iter().find(|m| m.kind == '#') {
                rides = count.n();
            }
        }
    }
    let ((mut here, start), goal) = (net.begin?, net.goal?);
    if net.wanted.is_some_and(|wanted| wanted != goal) {
        return None;
    }
    if here == goal {
        return None;
    }
    let mut now = Q::int(start)?;
    let mut before: Option<usize> = None;
    let mut used = 0;
    while here != goal {
        // Each place has at most one service out of it, so the route is forced.
        let index = net.services.iter().position(|v| v.from == here)?;
        if before.is_none() && boarding.is_some_and(|vehicle| vehicle != index) {
            return None;
        }
        let service = net.services.get(index)?;
        if let Some(last) = before {
            let stated = net
                .changes
                .iter()
                .find(|x| (x.0, x.1) == (last, index))
                .map(|x| x.2);
            now = now.plus(stated.or(net.every_change)?)?;
        }
        let ready = now.whole()?;
        let leaves = service.next(ready)?;
        // Without a stated rule, arriving on the very minute is not decided.
        if leaves == ready && !net.ties {
            return None;
        }
        now = Q::int(leaves)?.plus(service.ride?)?;
        (here, before) = (service.to, Some(index));
        used += 1;
        if used > net.services.len() {
            return None;
        }
    }
    // Every service and every stated change must belong to the journey.
    let counted = rides.is_none_or(|k| usize::try_from(k).ok() == Some(used));
    if !counted || used != net.services.len() || net.changes.len() > used.saturating_sub(1) {
        return None;
    }
    hhmm(now.whole()?)
}
