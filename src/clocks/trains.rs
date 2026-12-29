//! Two vehicles on one line between two places, with timed halts on the way.

use super::common::{clock, form, hhmm, plain, quantity, span, Form, Q};

struct Train {
    name: String,
    from: usize,
    leaves: i128,
    /// Distance covered per minute.
    speed: Q,
    /// Distance from its own start, minutes stopped, new speed if one is given.
    halts: Vec<(Q, Q, Option<Q>)>,
}

/// Where a vehicle is from each moment its speed changes, and when it arrives.
struct Path {
    steps: Vec<(Q, Q, Q)>,
    arrives: Q,
}

impl Path {
    fn of(train: &Train, length: Q) -> Option<Path> {
        let mut halts = train.halts.clone();
        halts.sort();
        let (mut at, mut covered, mut speed) = (Q::int(train.leaves)?, Q::ZERO, train.speed);
        let mut steps = vec![(at, covered, speed)];
        for (mark, pause, onward) in halts {
            if mark <= covered || mark >= length {
                return None;
            }
            at = at.plus(mark.minus(covered)?.over(speed)?)?;
            steps.push((at, mark, Q::ZERO));
            at = at.plus(pause)?;
            (covered, speed) = (mark, onward.unwrap_or(speed));
            steps.push((at, mark, speed));
        }
        let arrives = at.plus(length.minus(covered)?.over(speed)?)?;
        Some(Path { steps, arrives })
    }

    /// Distance from the start at a moment before arrival.
    fn covered(&self, at: Q) -> Option<Q> {
        let mut place = Q::ZERO;
        for &(from, mark, speed) in &self.steps {
            if from > at {
                break;
            }
            place = mark.plus(speed.times(at.minus(from)?)?)?;
        }
        Some(place)
    }

    fn moving(&self, at: Q) -> bool {
        let current = self.steps.iter().rev().find(|s| s.0 <= at);
        current.is_some_and(|s| s.2.positive())
    }
}

fn family(unit: &str) -> bool {
    unit.starts_with('k')
}

/// When two vehicles heading towards each other pass, or when one arrives.
pub(super) fn line(lines: &[String]) -> Option<String> {
    let mut ends: Option<(Vec<String>, Q, bool)> = None;
    let mut rest = Vec::new();
    for s in lines {
        let found = re!(
            r"^(?P<a>.+?) and (?P<b>.+?) are (?P<len>\S+) (?P<unit>km|kilometres|kilometers|miles) apart(?: by (?:rail|road|train))?(?:,? (?:with|on) (?:a |its own )?(?:separate|parallel|double|twin) tracks?(?: for each direction| in each direction| each way)?)?$"
        )
        .captures(s)
        .or_else(|| {
            re!(
                r"^the (?:distance|line|railway|route|road|track)(?: by rail| by road)? (?:from|between) (?P<a>.+?) (?:to|and) (?P<b>.+?) is (?P<len>\S+) (?P<unit>km|kilometres|kilometers|miles)(?: long)?$"
            )
            .captures(s)
        })
        .or_else(|| {
            re!(
                r"^(?P<a>.+?) is (?P<len>\S+) (?P<unit>km|kilometres|kilometers|miles) from (?P<b>.+?)(?: by (?:rail|road|train))?$"
            )
            .captures(s)
        });
        let Some(c) = found else {
            rest.push(s.as_str());
            continue;
        };
        let (a, b) = (c.name("a")?.as_str(), c.name("b")?.as_str());
        let length = quantity(c.name("len")?.as_str())?;
        if ends.is_some() || a == b || !plain(a, 3) || !plain(b, 3) || !length.positive() {
            return None;
        }
        ends = Some((
            vec![a.to_string(), b.to_string()],
            length,
            family(c.name("unit")?.as_str()),
        ));
    }
    let (places, length, metric) = ends?;
    let place = |s: &str| places.iter().position(|p| p == s);
    let speed = |amount: &str, unit: &str| {
        let pace = quantity(amount)?.over(Q::int(60)?)?;
        (pace.positive() && family(unit) == metric).then_some(pace)
    };
    let mut trains: Vec<Train> = Vec::new();
    let (mut asked, mut layout) = (None, false);
    for s in rest {
        if let Some(found) = form(s) {
            if found != Form::Clock || layout {
                return None;
            }
            layout = true;
        } else if re!(
            r"^(?:(?:the (?:two )?[a-z]+|they) (?:run|travel) on (?:separate|parallel|different) tracks|there is a separate track for each direction|each direction has its own track)$"
        )
        .is_match(s)
        {
        } else if let Some(c) = re!(
            r"^(?:an?|the|another) (.+?) (?:leaves|departs from|departs|sets off from|sets out from|pulls out of) (.+?)(?: for (.+?))? at (\d{1,2}:\d\d)(?: for (.+?))?(?:,| and)? (?:at|(?:runs|travels|goes|moves|running|travelling|traveling) at) (?:a (?:constant|steady) (?:speed of )?|a speed of )?(\S+) (km/h|kph|mph|kilometres per hour|kilometers per hour|miles per hour)(?:,? (?:without stopping|with no stops|non-stop|and does not stop|and never stops))?$"
        )
        .captures(s)
        {
            let name = c.get(1)?.as_str();
            let from = place(c.get(2)?.as_str())?;
            let to = match (c.get(3), c.get(5)) {
                (Some(m), None) | (None, Some(m)) => place(m.as_str())?,
                (None, None) => 1 - from,
                _ => return None,
            };
            if from == to || !plain(name, 3) || trains.iter().any(|t| t.name == name) {
                return None;
            }
            trains.push(Train {
                name: name.to_string(),
                from,
                leaves: clock(c.get(4)?.as_str())?,
                speed: speed(c.get(6)?.as_str(), c.get(7)?.as_str())?,
                halts: Vec::new(),
            });
        } else if let Some(c) = re!(
            r"^(?:it|the (?P<who>.+?)) (?:halts|stops|waits|pauses|is held|rests) for (?P<pause>.+?) at (?:an? |the )?(?P<site>.+?) (?P<mark>\S+) (?P<unit>km|kilometres|kilometers|miles) (?:from|out of|short of|before) (?P<near>.+?)(?:(?:,? and then|,? then| and) (?:carries on|continues|resumes|goes on|sets off again|proceeds|runs on)(?: at (?:the same speed|(?P<pace>\S+) (?P<per>km/h|kph|mph|kilometres per hour|kilometers per hour|miles per hour)))?)?$"
        )
        .captures(s)
        .or_else(|| {
            re!(
                r"^after (?P<mark>\S+) (?P<unit>km|kilometres|kilometers|miles),? (?:it|the (?P<who>.+?)) (?:halts|stops|waits|pauses|is held|rests) for (?P<pause>.+?)(?: at (?:an? |the )?(?P<site>.+?))?(?:(?:,? and then|,? then| and) (?:carries on|continues|resumes|goes on|sets off again|proceeds|runs on)(?: at (?:the same speed|(?P<pace>\S+) (?P<per>km/h|kph|mph|kilometres per hour|kilometers per hour|miles per hour)))?)?$"
            )
            .captures(s)
        }) {
            // "It" is the vehicle described just before.
            let index = match c.name("who") {
                Some(m) => trains.iter().position(|t| t.name == m.as_str())?,
                None => trains.len().checked_sub(1)?,
            };
            let pause = span(c.name("pause")?.as_str())?;
            let mark = quantity(c.name("mark")?.as_str())?;
            let train = trains.get_mut(index)?;
            // "After 90 km" is measured from where the vehicle set out.
            let near = match c.name("near") {
                Some(m) => place(m.as_str())?,
                None => train.from,
            };
            let onward = match (c.name("pace"), c.name("per")) {
                (Some(amount), Some(unit)) => Some(speed(amount.as_str(), unit.as_str())?),
                _ => None,
            };
            let mark = if near == train.from { mark } else { length.minus(mark)? };
            let sited = c.name("site").is_none_or(|m| plain(m.as_str(), 3));
            let fits = sited && family(c.name("unit")?.as_str()) == metric;
            if !fits || !pause.positive() || train.halts.len() >= 6 {
                return None;
            }
            train.halts.push((mark, pause, onward));
        } else if let Some(c) = re!(
            r"^(?:at what time|what time|when) (?:do (?:the (?:two )?[a-z]+|they|the (.+?) and the (.+?)) (?:pass each other|pass one another|meet each other|cross each other|meet|cross|pass)|does the (.+?) (?:pass|meet|cross) the (.+))$"
        )
        .captures(s)
        {
            if asked.is_some() {
                return None;
            }
            asked = Some(match (c.get(1).or(c.get(3)), c.get(2).or(c.get(4))) {
                (Some(a), Some(b)) => (Some((a.as_str(), b.as_str())), None),
                _ => (None, None),
            });
        } else {
            let c = re!(
                r"^(?:at what time|what time|when) does the (.+?) (?:reach|arrive at|arrive in|get to|pull into|get into) (.+)$"
            )
            .captures(s)?;
            if asked.is_some() {
                return None;
            }
            asked = Some((None, Some((c.get(1)?.as_str(), place(c.get(2)?.as_str())?))));
        }
    }
    if !layout {
        return None;
    }
    let moment = match asked? {
        (_, Some((name, to))) => {
            let train = trains.iter().find(|t| t.name == name)?;
            if trains.len() > 2 || to == train.from {
                return None;
            }
            Path::of(train, length)?.arrives
        }
        (named, None) => {
            let [one, other] = trains.as_slice() else {
                return None;
            };
            let known = |n: &str| n == one.name || n == other.name;
            if one.from == other.from
                || named.is_some_and(|(a, b)| a == b || !known(a) || !known(b))
            {
                return None;
            }
            passing(&Path::of(one, length)?, &Path::of(other, length)?, length)?
        }
    };
    hhmm(moment.whole()?)
}

/// The one moment at which two vehicles from opposite ends are at the same spot.
fn passing(one: &Path, other: &Path, length: Q) -> Option<Q> {
    let begin = one.steps.first()?.0.max(other.steps.first()?.0);
    let end = one.arrives.min(other.arrives);
    let gap = |at: Q| length.minus(one.covered(at)?)?.minus(other.covered(at)?);
    if begin >= end || !gap(begin)?.positive() {
        return None;
    }
    let mut marks: Vec<Q> = one.steps.iter().chain(&other.steps).map(|s| s.0).collect();
    marks.push(end);
    marks.retain(|m| *m > begin && *m <= end);
    marks.sort();
    let mut before = begin;
    for mark in marks {
        let (open, shut) = (gap(before)?, gap(mark)?);
        if shut.positive() {
            before = mark;
            continue;
        }
        // Between two marks both speeds are fixed, so the gap closes evenly.
        let closing = open.minus(shut)?.over(mark.minus(before)?)?;
        let at = before.plus(open.over(closing)?)?;
        let (a, b) = (one.covered(at)?, other.covered(at)?);
        // Two vehicles standing at the same spot have no single passing moment.
        let stuck = !one.moving(at) && !other.moving(at);
        if !a.positive() || !b.positive() || at >= end || stuck {
            return None;
        }
        return Some(at);
    }
    None
}
