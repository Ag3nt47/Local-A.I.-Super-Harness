//! A chain of timetabled services with changes between them.

use super::common::{clauses, clock, count, form, hhmm, plain, span, Form, Q};

enum Times {
    /// First departure and the gap between departures, in minutes.
    Every(i128, i128),
    /// Minutes past each hour.
    Past(Vec<i128>),
}

struct Service {
    name: String,
    from: usize,
    to: usize,
    times: Times,
    ride: Q,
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

/// "at 07:05 and every 25 minutes after that" and its relatives.
fn times(s: &str) -> Option<Times> {
    let found = re!(
        r"^at (\d{1,2}:\d\d),? and (?:then )?every (\S+) minutes (?:after that|thereafter|afterwards|from then on)$"
    )
    .captures(s)
    .map(|c| (c.get(1), c.get(2)))
    .or_else(|| {
        re!(r"^every (\S+) minutes (?:from|starting at|starting from|beginning at) (\d{1,2}:\d\d)(?: onwards)?$")
            .captures(s)
            .map(|c| (c.get(2), c.get(1)))
    });
    if let Some((first, gap)) = found {
        let gap = count(gap?.as_str())?;
        return (1..=1440)
            .contains(&gap)
            .then_some(Times::Every(clock(first?.as_str())?, gap));
    }
    if re!(r"^(?:every hour )?on the hour(?: every hour)?$").is_match(s) {
        return Some(Times::Past(vec![0]));
    }
    let c = re!(r"^at (.+?) (?:minutes? )?past (?:every|each|the) hour$").captures(s)?;
    let mut minutes = Vec::new();
    for word in clauses(c.get(1)?.as_str()) {
        let minute = count(word).filter(|m| *m < 60)?;
        if minutes.contains(&minute) {
            return None;
        }
        minutes.push(minute);
    }
    Some(Times::Past(minutes))
}

/// Whether a plural service name and a singular word name the same vehicle.
fn same_vehicle(plural: &str, single: &str) -> bool {
    let ies = single.strip_suffix('y').map(|stem| format!("{stem}ies"));
    plural == format!("{single}s")
        || plural == format!("{single}es")
        || ies.as_deref() == Some(plural)
}

/// The earliest arrival at the end of a chain of connecting services.
pub(super) fn connections(lines: &[String]) -> Option<String> {
    let mut places: Vec<String> = Vec::new();
    let mut services: Vec<Service> = Vec::new();
    let mut rest = Vec::new();
    for s in lines {
        // "Buses from A to B leave ..." or "Buses leave A for B ...".
        let service = re!(
            r"^(?:the )?([a-z]+) from (.+?) to (.+?) (?:leave|depart|run|go|sail) (.+?),? and take (.+?)(?: each| each way| for the trip| for the journey| for the crossing)?$"
        )
        .captures(s)
        .or_else(|| {
            re!(
                r"^(?:the )?([a-z]+) (?:leave|depart|run from|go from|sail from) (.+?) (?:for|to) (.+?) ((?:at|every) .+?|on the hour),? and take (.+?)(?: each| each way| for the trip| for the journey| for the crossing)?$"
            )
            .captures(s)
        });
        let Some(c) = service else {
            rest.push(s.as_str());
            continue;
        };
        let name = c.get(1)?.as_str();
        let mut ends = [0, 0];
        for (slot, group) in ends.iter_mut().zip([2, 3]) {
            let place = c.get(group)?.as_str();
            *slot = match places.iter().position(|p| p == place) {
                Some(index) => index,
                None => {
                    plain(place, 3).then_some(())?;
                    places.push(place.to_string());
                    places.len() - 1
                }
            };
        }
        let [from, to] = ends;
        let ride = span(c.get(5)?.as_str())?;
        let fresh = services
            .iter()
            .all(|v| v.name != name && v.from != from && v.to != to);
        if !fresh || from == to || !plain(name, 1) || !ride.positive() || services.len() >= 8 {
            return None;
        }
        services.push(Service {
            name: name.to_string(),
            from,
            to,
            times: times(c.get(4)?.as_str())?,
            ride,
        });
    }
    if services.is_empty() {
        return None;
    }
    let vehicle = |single: &str| services.iter().position(|v| same_vehicle(&v.name, single));
    // A place may be named with its stop: "the Ashby bus stop".
    let stop = |s: &str| {
        let s = s.strip_prefix("the ").unwrap_or(s);
        places.iter().position(|p| {
            let words: Vec<&str> = match s.strip_prefix(p.as_str()) {
                Some("") => return true,
                Some(tail) if tail.starts_with(' ') => tail.split(' ').skip(1).collect(),
                _ => return false,
            };
            let site = |w: &str| {
                matches!(
                    w,
                    "stop" | "station" | "terminal" | "pier" | "quay" | "stand" | "dock"
                )
            };
            match words.as_slice() {
                [last] => site(last),
                [kind, last] => site(last) && vehicle(kind).is_some(),
                _ => false,
            }
        })
    };
    let mut changes: Vec<(usize, usize, Q)> = Vec::new();
    let (mut every_change, mut ties, mut layout) = (None, false, false);
    let (mut begin, mut goal) = (None, None);
    for s in rest {
        if let Some(found) = form(s) {
            if found != Form::Clock || layout {
                return None;
            }
            layout = true;
        } else if re!(
            r"^(?:(?:a|each|any) (?:connection|service|departure) is (?:caught|made) if you are ready (?:at or before|no later than|by) its departure(?: time)?|you can (?:still )?(?:catch|board) (?:a|any) (?:connection|service|departure) (?:that|which) (?:leaves|departs) (?:at )?the (?:exact |very |same )?(?:minute|moment|time) you are ready)$"
        )
        .is_match(s)
        {
            ties = true;
        } else if let Some(c) =
            re!(r"^(?:each|every) (?:change|transfer|connection) takes (.+)$").captures(s)
        {
            if every_change.is_some() {
                return None;
            }
            every_change = Some(span(c.get(1)?.as_str())?);
        } else if re!(r"\b(?:changing|change|transfer|transferring) from ").is_match(s) {
            for clause in clauses(s) {
                let c = re!(
                    r"^(?:changing|transferring|the change|the transfer) from (?:the )?(?P<a>[a-z]+) to (?:the )?(?P<b>[a-z]+) takes (?P<time>.+)$"
                )
                .captures(clause)
                .or_else(|| {
                    re!(
                        r"^(?:it takes|allow|you need) (?P<time>.+?) to (?:change|transfer) from (?:the )?(?P<a>[a-z]+) to (?:the )?(?P<b>[a-z]+)$"
                    )
                    .captures(clause)
                })?;
                let pair = (vehicle(c.name("a")?.as_str())?, vehicle(c.name("b")?.as_str())?);
                if changes.iter().any(|x| (x.0, x.1) == pair) {
                    return None;
                }
                changes.push((pair.0, pair.1, span(c.name("time")?.as_str())?));
            }
        } else {
            let (start, end) = match re!(
                r"^(?:if you (?:reach|arrive at|get to|are at|start from|start at|leave from)|starting from|starting at|leaving from) (.+?) at (\d{1,2}:\d\d), (wh.+)$"
            )
            .captures(s)
            {
                Some(c) => (Some((c.get(1)?.as_str(), c.get(2)?.as_str())), Some(c.get(3)?.as_str())),
                None => match re!(r"^you (?:reach|arrive at|get to|are at) (.+?) at (\d{1,2}:\d\d)$")
                    .captures(s)
                {
                    Some(c) => (Some((c.get(1)?.as_str(), c.get(2)?.as_str())), None),
                    None => (None, Some(s)),
                },
            };
            if let Some((place, at)) = start {
                if begin.is_some() {
                    return None;
                }
                begin = Some((stop(place)?, clock(at)?));
            }
            if let Some(question) = end {
                let c = re!(
                    r"^(?:what|when) is the earliest(?: time)?(?: at which| that)? you can (?:arrive in|arrive at|reach|get to|be in) (.+)$"
                )
                .captures(question)?;
                if goal.is_some() {
                    return None;
                }
                goal = Some(stop(c.get(1)?.as_str())?);
            }
        }
    }
    let ((mut here, start), goal) = (begin?, goal?);
    if !layout || here == goal {
        return None;
    }
    let mut now = Q::int(start)?;
    let mut before: Option<usize> = None;
    let mut used = 0;
    while here != goal {
        // Each place has at most one service out of it, so the route is forced.
        let index = services.iter().position(|v| v.from == here)?;
        let service = services.get(index)?;
        if let Some(last) = before {
            let stated = changes
                .iter()
                .find(|x| (x.0, x.1) == (last, index))
                .map(|x| x.2);
            now = now.plus(stated.or(every_change)?)?;
        }
        let ready = now.whole()?;
        let leaves = service.next(ready)?;
        // Without a stated rule, arriving on the very minute is not decided.
        if leaves == ready && !ties {
            return None;
        }
        now = Q::int(leaves)?.plus(service.ride)?;
        (here, before) = (service.to, Some(index));
        used += 1;
        if used > services.len() {
            return None;
        }
    }
    // Every service and every stated change must belong to the journey.
    if used != services.len() || changes.len() > used.saturating_sub(1) {
        return None;
    }
    hhmm(now.whole()?)
}
