//! A journey of timed legs between places whose clocks differ by fixed amounts.
//! Only the total time on the way and the clock shift between the first
//! and the last place matter, so the sentences are read for those roles.

use super::calendar::weekday_title;
use super::common::{hhmm, Form, Q};
use super::read::{
    grounded, named, names, scan, timed, Found, Item, Kind, Line, Problem, Val, EVERYDAY,
};

/// Roles: `+` ahead, `-` behind, `W` a wait, `L` a leg's length, `n` a leg,
/// `D` departing, `a` arriving, `l` local time.
const ROLES: &[(&str, char)] = &[
    ("flies for", 'L'),
    ("fly for", 'L'),
    ("flying for", 'L'),
    ("in the air for", 'L'),
    ("airborne for", 'L'),
    ("ahead of", '+'),
    ("ahead", '+'),
    ("in front of", '+'),
    ("behind", '-'),
    ("waits", 'W'),
    ("wait", 'W'),
    ("waiting", 'W'),
    ("layover", 'W'),
    ("stopover", 'W'),
    ("stop", 'W'),
    ("stops", 'W'),
    ("pause", 'W'),
    ("pauses", 'W'),
    ("spends", 'W'),
    ("connection", 'W'),
    ("transit", 'W'),
    ("on the ground", 'W'),
    ("lasts", 'L'),
    ("lasting", 'L'),
    ("takes", 'L'),
    ("taking", 'L'),
    ("long", 'L'),
    ("duration", 'L'),
    ("flight", 'n'),
    ("flights", 'n'),
    ("crossing", 'n'),
    ("leg", 'n'),
    ("hop", 'n'),
    ("sailing", 'n'),
    ("voyage", 'n'),
    ("journey", 'n'),
    ("ride", 'n'),
    ("trip", 'n'),
    ("drive", 'n'),
    ("leaves", 'D'),
    ("leave", 'D'),
    ("departs", 'D'),
    ("depart", 'D'),
    ("departure", 'D'),
    ("takes off", 'D'),
    ("take off", 'D'),
    ("sets off", 'D'),
    ("sets out", 'D'),
    ("starts", 'D'),
    ("start", 'D'),
    ("begins", 'D'),
    ("leaving", 'D'),
    ("departing", 'D'),
    ("pulls out", 'D'),
    ("sails", 'D'),
    ("flies out", 'D'),
    ("on arrival", 'a'),
    ("upon arrival", 'a'),
    ("arrival", 'a'),
    ("lands", 'a'),
    ("land", 'a'),
    ("arrives", 'a'),
    ("arrive", 'a'),
    ("touches down", 'a'),
    ("touch down", 'a'),
    ("reaches", 'a'),
    ("reach", 'a'),
    ("gets in", 'a'),
    ("get in", 'a'),
    ("gets to", 'a'),
    ("get to", 'a'),
    ("local time", 'l'),
    ("local", 'l'),
    ("after that", ' '),
    ("one another", ' '),
];

const VOUCHED: &[&str] = &["after", "following"];

struct Trip {
    places: Vec<Vec<String>>,
    traveller: Option<String>,
    /// (a, b, minutes): the clocks of `a` are that far ahead of the clocks of `b`.
    gaps: Vec<(usize, usize, Q)>,
    legs: Vec<Q>,
    waits: Vec<(usize, Q)>,
    /// Origin, the place whose clock the departure is read on, and the local
    /// minute of the week.
    leaves: Option<(usize, usize, i128)>,
    /// The place whose clock is asked for, if named, and the landing place.
    asked: Option<(Option<usize>, Option<usize>)>,
}

impl Trip {
    fn place(&self, line: &Line, at: usize) -> Found {
        let (index, len) = named(line, at, &self.places)?;
        let val = Val::N(i128::try_from(index).ok()?);
        // "Kessby time" names a clock, not a stop.
        Some(match line.text(at + len) {
            "time" => ('Z', len + 1, val),
            _ => ('P', len, val),
        })
    }

    fn scan(&self, line: &Line) -> super::read::Scan {
        scan(line, ROLES, |at| {
            let tok = line.toks.get(at)?;
            let text = tok.text.strip_suffix("'s").unwrap_or(&tok.text);
            // "Flight two" numbers a leg; it measures nothing.
            let label = matches!(tok.kind, Kind::Num(_))
                && at > 0
                && ROLES
                    .iter()
                    .any(|(word, kind)| *kind == 'n' && *word == line.before(at));
            let leg = |i: usize| {
                ROLES
                    .iter()
                    .any(|(word, kind)| *kind == 'n' && *word == line.text(i))
            };
            // "The second flight": an ordinal only counts off the legs.
            let counted = (matches!(tok.kind, Kind::Ord(_)) || matches!(text, "last" | "final"))
                && leg(at + 1);
            if label || counted || (tok.cap && Some(text) == self.traveller.as_deref()) {
                return Some((' ', 1, Val::None));
            }
            self.place(line, at).or_else(|| timed(line, at))
        })
    }

    /// "Kessby's clocks are 5 hours ahead of Port Arlo's", clause by clause.
    fn offsets(&mut self, items: &[Item]) -> Option<()> {
        for clause in items.chunks(4) {
            let [a, gap, way, b] = clause else {
                return None;
            };
            let (a, b) = (a.index()?, b.index()?);
            let minutes = gap.q().filter(|m| !m.negative())?;
            let signed = if way.kind == '+' {
                minutes
            } else {
                Q::ZERO.minus(minutes)?
            };
            (a != b).then_some(())?;
            self.gaps.push((a, b, signed));
        }
        Some(())
    }

    /// The departure, the legs and the waits of one sentence.
    fn travel(&mut self, line: &Line, items: &[Item]) -> Option<()> {
        let spans: Vec<usize> = (0..items.len())
            .filter(|i| items.get(*i).is_some_and(|m| m.kind == 'd'))
            .collect();
        let first = spans.first().copied().unwrap_or(items.len());
        let timed: Vec<&Item> = items.iter().filter(|m| "@t".contains(m.kind)).collect();
        if let [time] = timed.as_slice() {
            let head = items.get(..first)?;
            let days: Vec<&Item> = items.iter().filter(|m| m.kind == 'w').collect();
            let [day] = days.as_slice() else {
                return None;
            };
            // Where the journey starts: the one place named with the departure.
            let bound = |m: &&Item| {
                matches!(
                    line.before(m.at),
                    "to" | "for" | "towards" | "toward" | "into"
                )
            };
            let leaving = head.iter().filter(|m| m.kind == 'P' && !bound(m));
            let mut stops: Vec<usize> = leaving.filter_map(Item::index).collect();
            stops.dedup();
            let zones: Vec<usize> = head
                .iter()
                .filter(|m| m.kind == 'Z')
                .filter_map(Item::index)
                .collect();
            let origin = match (stops.as_slice(), zones.as_slice()) {
                ([one], _) => *one,
                ([], [one]) => *one,
                _ => return None,
            };
            let clock = match zones.as_slice() {
                [] => origin,
                [one] => *one,
                _ => return None,
            };
            if self.leaves.is_some() || !head.iter().any(|m| m.kind == 'D') {
                return None;
            }
            self.leaves = Some((origin, clock, day.n()? * 1440 + time.n()?));
        } else if !timed.is_empty() || items.iter().any(|m| m.kind == 'w') {
            return None;
        }
        for (k, &at) in spans.iter().enumerate() {
            let from = k
                .checked_sub(1)
                .and_then(|p| spans.get(p))
                .map_or(0, |p| p + 1);
            let to = spans.get(k + 1).copied().unwrap_or(items.len());
            let minutes = items.get(at)?.q().filter(|m| m.positive())?;
            // The nearest role word before the length says what it measures;
            // for a verb ("the layover lasts ...") its subject does.
            let lead = items.get(from..at)?;
            let before = lead.iter().rposition(|m| "WLn".contains(m.kind));
            let subject = before
                .and_then(|p| lead.get(..p))
                .and_then(|head| head.iter().rev().find(|m| "Wn".contains(m.kind)));
            let before = match (before.and_then(|p| lead.get(p)), subject) {
                (Some(verb), Some(noun)) if verb.kind == 'L' && noun.kind == 'W' => Some(noun),
                (role, _) => role,
            };
            let after = items
                .get(at + 1..to)?
                .iter()
                .find(|m| "Wn".contains(m.kind));
            let role = match (before, after) {
                (Some(role), _) => role.kind,
                (None, Some(role)) if k + 1 == spans.len() || role.kind == 'W' => role.kind,
                _ => return None,
            };
            if role == 'W' {
                // The stop is the place named with the wait; failing that
                // ("a layover there") the place named last before it.
                let next = items.get(at + 1..to)?;
                let ahead = next
                    .iter()
                    .take_while(|m| !"nLDa".contains(m.kind))
                    .find(|m| m.kind == 'P');
                let back = items.get(..at)?.iter().rev().find(|m| m.kind == 'P');
                let stop = ahead.or(back)?.index()?;
                if self.waits.iter().any(|w| w.0 == stop) {
                    return None;
                }
                self.waits.push((stop, minutes));
            } else {
                self.legs.push(minutes);
            }
        }
        Some(())
    }

    /// Each place's clock relative to one place, when the gaps agree.
    fn shifts(&self, from: usize) -> Option<Vec<Option<Q>>> {
        let mut known: Vec<Option<Q>> = vec![None; self.places.len()];
        *known.get_mut(from)? = Some(Q::ZERO);
        for _ in 0..self.places.len() {
            for &(a, b, gap) in &self.gaps {
                match (known.get(a).copied()?, known.get(b).copied()?) {
                    (Some(x), Some(y)) if x.minus(y)? != gap => return None,
                    (Some(x), None) => *known.get_mut(b)? = Some(x.minus(gap)?),
                    (None, Some(y)) => *known.get_mut(a)? = Some(y.plus(gap)?),
                    _ => {}
                }
            }
        }
        Some(known)
    }
}

/// The local weekday and time at the end of a journey across time zones.
pub(super) fn journey(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    let shifted = lines.iter().any(|l| l.has_any(&["ahead", "behind"]));
    if problem.form != Form::DayClock || !shifted {
        return None;
    }
    // The traveller opens the story; every other capitalised name is a place.
    let traveller = lines.first().and_then(|l| {
        let (head, next) = (l.toks.first()?, l.toks.get(1)?);
        let named = head.word() && head.cap && !next.cap && !EVERYDAY.contains(&head.text.as_str());
        named.then(|| head.text.clone())
    });
    let mut trip = Trip {
        places: names(lines, traveller.as_deref()),
        traveller,
        gaps: Vec::new(),
        legs: Vec::new(),
        waits: Vec::new(),
        leaves: None,
        asked: None,
    };
    let n = trip.places.len();
    if !(2..=6).contains(&n) || lines.iter().map(Line::clocks).sum::<usize>() != 1 {
        return None;
    }
    for (index, line) in lines.iter().enumerate() {
        let found = trip.scan(line);
        found.safe(line, VOUCHED).then_some(())?;
        let shape = found.shape.as_str();
        if shape.contains(['+', '-']) {
            // "... to Vale, where the local time is 5 hours behind Umber":
            // the clock differences are read first, the rest is travel.
            let clause = re!(r"[PZ]l?d[+-][PZ]");
            let (mut gaps, mut rest) = (Vec::new(), Vec::new());
            let mut at = 0;
            for found_at in clause.find_iter(shape) {
                rest.extend(found.items.get(at..found_at.start())?.iter().cloned());
                let part = found.items.get(found_at.start()..found_at.end())?;
                gaps.extend(part.iter().filter(|m| m.kind != 'l').cloned());
                at = found_at.end();
            }
            rest.extend(found.items.get(at..)?.iter().cloned());
            if gaps.is_empty() || rest.iter().any(|m| "+-".contains(m.kind)) {
                return None;
            }
            trip.offsets(&gaps)?;
            if !rest.is_empty() {
                let kinds = rest.iter().all(|m| "PZl@twDaWLnd".contains(m.kind));
                kinds.then_some(())?;
                trip.travel(line, &rest)?;
            }
        } else if line.asks {
            let named = line.has_any(&["day", "weekday"]) && line.has_any(&["time", "hour"]);
            let wh = line.has_any(&["what", "which", "when"]);
            let verb = shape
                .find('a')
                .filter(|_| shape.matches('a').count() == 1)?;
            let simple = shape.bytes().all(|b| b"PZla".contains(&b));
            if trip.asked.is_some() || !named || !wh || !simple {
                return None;
            }
            grounded(lines, line, &found, &["weekday"]).then_some(())?;
            // A place right after the arriving verb is where the journey ends;
            // any other place names the clock to read.
            let (mut clock, mut lands) = (Vec::new(), Vec::new());
            for (i, item) in found.items.iter().enumerate() {
                match item.kind {
                    'P' if i == verb + 1 => lands.push(item.index()?),
                    'P' | 'Z' => clock.push(item.index()?),
                    _ => {}
                }
            }
            if clock.len() > 1 || lands.len() > 1 {
                return None;
            }
            let (clock, lands) = (clock.first().copied(), lands.first().copied());
            // "Local" time, or no clock named at all, means the landing place.
            (clock.is_some() || lands.is_some() || shape.contains('l')).then_some(())?;
            trip.asked = Some((clock.or(lands), lands));
        } else if shape.bytes().all(|b| b"PZl@twDaWLnd".contains(&b)) {
            let idle = !shape.bytes().any(|b| b"PZ@twd".contains(&b));
            if idle && index != 0 {
                return None;
            }
            trip.travel(line, &found.items)?;
        } else {
            return None;
        }
    }
    let (origin, clock, leaves) = trip.leaves?;
    let (zone, lands) = trip.asked?;
    // The journey ends at the one place that is neither the start nor a stop.
    let ends: Vec<usize> = (0..n)
        .filter(|p| *p != origin && !trip.waits.iter().any(|w| w.0 == *p))
        .collect();
    let [last] = ends.as_slice() else {
        return None;
    };
    let stops = trip.waits.len();
    let sound = clock == origin
        // Without a landing place of its own, the question must ask for the
        // clock where the whole journey ends, not at a stop on the way.
        && lands.or(zone).is_none_or(|p| p == *last)
        && trip.legs.len() == stops + 1
        && stops + 2 == n
        && trip.waits.iter().all(|w| w.0 != origin);
    if !sound {
        return None;
    }
    let mut total = Q::ZERO;
    for part in trip.legs.iter().chain(trip.waits.iter().map(|w| &w.1)) {
        total = total.plus(*part)?;
    }
    let shift = trip.shifts(origin)?.get(zone.unwrap_or(*last)).copied()??;
    // Every place must be tied to the others by the stated clock differences.
    trip.shifts(origin)?
        .iter()
        .all(Option::is_some)
        .then_some(())?;
    let local = Q::int(leaves)?.plus(total)?.plus(shift)?.whole()?;
    let day = weekday_title(local.div_euclid(1440))?;
    Some(format!("{day} {}", hhmm(local.rem_euclid(1440))?))
}
