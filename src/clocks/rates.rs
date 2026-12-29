//! Filling questions: devices that switch on and off at clock times until a
//! vessel is full. The running-total engine is shared with the work crews.

use super::common::{clauses, clock, count, form, hhmm, label, plain, span, Form, Q};

/// A source switching on or off at a minute of the day.
pub(super) type Event = (i128, usize, bool);

/// When the running total first reaches one whole job, and what ran then.
pub(super) fn finish(
    start: i128,
    rates: &[Q],
    initial: &[bool],
    events: &[Event],
) -> Option<(Q, Vec<bool>)> {
    if rates.len() != initial.len() || events.len() > 40 {
        return None;
    }
    let mut events = events.to_vec();
    events.sort_by_key(|e| e.0);
    let mut on = initial.to_vec();
    let (mut level, mut now, mut i) = (Q::ZERO, start, 0);
    loop {
        let mut rate = Q::ZERO;
        for (r, running) in rates.iter().zip(&on) {
            if *running {
                rate = rate.plus(*r)?;
            }
        }
        let done = match rate.positive() {
            true => Some(Q::int(now)?.plus(Q::ONE.minus(level)?.over(rate)?)?),
            false => None,
        };
        let Some(&(at, _, _)) = events.get(i) else {
            return Some((done?, on));
        };
        if at < now {
            return None;
        }
        if let Some(done) = done {
            // A change listed for after the job is done would contradict the story.
            if done < Q::int(at)? {
                return None;
            }
            if done == Q::int(at)? {
                return events.iter().all(|e| e.0 <= at).then_some((done, on));
            }
        }
        level = level.plus(rate.times(Q::int(at - now)?)?)?;
        // Draining an empty vessel is not something the model describes.
        if level.negative() {
            return None;
        }
        now = at;
        let mut changed = Vec::new();
        while let Some(&(t, who, state)) = events.get(i) {
            if t != at {
                break;
            }
            let slot = on.get_mut(who)?;
            if *slot == state || changed.contains(&who) {
                return None;
            }
            *slot = state;
            changed.push(who);
            i += 1;
        }
    }
}

#[derive(Default)]
struct Tank {
    devices: Vec<(String, Q)>,
    noun: Option<String>,
}

/// A device name without its article or "alone" markers.
fn solo(s: &str) -> Option<&str> {
    let mut s = s.strip_prefix("the ").unwrap_or(s);
    for tail in [" alone", " on its own", " by itself"] {
        s = s.strip_suffix(tail).unwrap_or(s);
    }
    // The label after the kind may be any letter or number, "a" included.
    let (kind, tag) = s.split_once(' ').unwrap_or((s, "0"));
    (plain(kind, 1) && (tag == "0" || label(tag))).then_some(s)
}

/// Reads "inlet A alone would fill an empty tank in 6 hours, and ...".
fn flows(s: &str, tank: &mut Tank) -> Option<()> {
    let s = re!(
        r",? when (?:it is )?open (?:with|and) (?:both|all|all the|both the|all (?:two|three|four|five)|the|every|the other) [a-z]+ (?:are )?(?:turned |shut |switched )?(?:off|shut|closed),?"
    )
    .replace(s, " alone");
    let mut verb = None;
    for clause in clauses(&s) {
        // Either "X would fill the tank in T" or "X takes T to fill the tank".
        let full = re!(
            r"^(?P<who>.+?) (?:(?:would|could|can|will) (?P<verb>fill|empty|drain)|(?P<does>fills|empties|drains)) (?:(?:an?|the) (?P<state>empty |full )?(?P<noun>[a-z]+)|it)(?: completely)? in (?P<time>.+)$"
        )
        .captures(clause)
        .or_else(|| {
            re!(
                r"^(?P<who>.+?) (?:would take|takes|would need|needs) (?P<time>.+?) to (?P<verb>fill|empty|drain) (?:(?:an?|the) (?P<state>empty |full )?(?P<noun>[a-z]+)|it)(?: completely)?(?: alone| on its own| by itself)?$"
            )
            .captures(clause)
        });
        let (subject, time) = if let Some(c) = full {
            let fills = c
                .name("verb")
                .or(c.name("does"))?
                .as_str()
                .starts_with("fill");
            match (fills, c.name("state").map(|m| m.as_str())) {
                (true, Some("full ")) | (false, Some("empty ")) => return None,
                _ => {}
            }
            match (c.name("noun").map(|m| m.as_str()), &tank.noun) {
                (Some(noun), Some(known)) if noun != known => return None,
                (Some(noun), None) => tank.noun = Some(noun.to_string()),
                (None, None) => return None,
                _ => {}
            }
            verb = Some(fills);
            (c.name("who")?.as_str(), c.name("time")?.as_str())
        } else {
            // "..., inlet B in 4 hours" borrows the verb of the clause before it.
            let c = re!(r"^(.+?) in (.+)$").captures(clause)?;
            (c.get(1)?.as_str(), c.get(2)?.as_str())
        };
        let fills = verb?;
        let key = solo(subject)?;
        let mut time = time;
        for tail in [" alone", " on its own", " by itself"] {
            time = time.strip_suffix(tail).unwrap_or(time);
        }
        let minutes = span(time)?;
        if !minutes.positive() || tank.devices.iter().any(|d| d.0 == key) {
            return None;
        }
        let rate = Q::ONE.over(minutes)?;
        let rate = if fills { rate } else { Q::ZERO.minus(rate)? };
        tank.devices.push((key.to_string(), rate));
    }
    Some(())
}

fn pick_one(devices: &[(String, Q)], s: &str) -> Option<Vec<usize>> {
    let s = s.strip_prefix("the ").unwrap_or(s);
    if let Some(i) = devices.iter().position(|d| d.0 == s) {
        return Some(vec![i]);
    }
    // "both inlets", "all three pipes": every device of that kind.
    let (lead, plural) = s.rsplit_once(' ').unwrap_or(("", s));
    let kind = plural.strip_suffix('s')?;
    let members: Vec<usize> = (0..devices.len())
        .filter(|i| {
            devices
                .get(*i)
                .is_some_and(|d| d.0.split(' ').next() == Some(kind))
        })
        .collect();
    let size = i128::try_from(members.len()).ok()?;
    let fits = match lead {
        "" | "all" | "all the" => size >= 1,
        "both" | "both the" => size == 2,
        _ => count(lead.strip_prefix("all ").unwrap_or(lead)) == Some(size) && size >= 2,
    };
    fits.then_some(members)
}

fn pick(devices: &[(String, Q)], s: &str) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for part in s.split(" and ") {
        for i in pick_one(devices, part)? {
            if out.contains(&i) {
                return None;
            }
            out.push(i);
        }
    }
    Some(out)
}

fn running(s: &str) -> Option<bool> {
    match s {
        "turned on" | "switched on" | "opened" | "started" | "open" | "on" | "running" => {
            Some(true)
        }
        "turned off" | "switched off" | "shut off" | "stopped" | "shut" | "closed" | "off" => {
            Some(false)
        }
        _ => None,
    }
}

struct Filling {
    tank: Tank,
    start: Option<i128>,
    sets: Vec<Event>,
    otherwise: Vec<Option<bool>>,
}

impl Filling {
    /// One statement about the state of things at minute `at`.
    fn state(&mut self, clause: &str, at: i128) -> Option<()> {
        if let Some(c) = re!(r"^the ([a-z]+) is (?:completely )?empty$").captures(clause) {
            if Some(c.get(1)?.as_str()) != self.tank.noun.as_deref()
                || self.start.is_some_and(|s| s != at)
            {
                return None;
            }
            self.start = Some(at);
            return Some(());
        }
        let c = re!(
            r"^(.+?) (?:is|are) (?:also |then |now )?(turned on|switched on|opened|started|open|on|running|turned off|switched off|shut off|stopped|shut|closed|off)(?: again)?$"
        )
        .captures(clause)?;
        let state = running(c.get(2)?.as_str())?;
        for i in pick(&self.tank.devices, c.get(1)?.as_str())? {
            self.sets.push((at, i, state));
        }
        Some(())
    }
}

/// When a vessel fed and drained by switched devices is full.
pub(super) fn cistern(lines: &[String]) -> Option<String> {
    let mut tank = Tank::default();
    let mut rest = Vec::new();
    for s in lines {
        if re!(r"\b(?:(?:would|could|can|will|to) (?:fill|empty|drain)|fills|empties|drains) ")
            .is_match(s)
        {
            flows(s, &mut tank)?;
        } else {
            rest.push(s.as_str());
        }
    }
    let noun = tank.noun.clone()?;
    let n = tank.devices.len();
    if !(1..=8).contains(&n) {
        return None;
    }
    let mut job = Filling {
        tank,
        start: None,
        sets: Vec::new(),
        otherwise: vec![None; n],
    };
    let mut kept: Vec<usize> = Vec::new();
    let (mut asked, mut layout) = (false, false);
    for s in rest {
        if let Some(found) = form(s) {
            if found != Form::Clock || layout {
                return None;
            }
            layout = true;
        } else if re!(
            r"^(?:all )?(?:the )?(?:flow )?rates are (?:constant|steady)(?: and (?:simply )?(?:add or subtract|add|add up|are additive|combine))?$"
        )
        .is_match(s)
        {
        } else if let Some(c) = re!(
            r"^(?:at what time|what time|when) (?:is|will|does) (?:it|the ([a-z]+)) (?:be |become |first |completely )*(?:full|fill up)$"
        )
        .captures(s)
        {
            if asked || c.get(1).is_some_and(|m| m.as_str() != noun) {
                return None;
            }
            asked = true;
        } else if let Some(c) = re!(
            r"^(.+?) (?:stay|stays|remain|remains|are left|is left) (?:on|open|running) until (?:it|the ([a-z]+)) is full$"
        )
        .captures(s)
        {
            if c.get(2).is_some_and(|m| m.as_str() != noun) {
                return None;
            }
            kept.extend(pick(&job.tank.devices, c.get(1)?.as_str())?);
        } else if let Some(c) = re!(
            r"^(.+?) (?:is|are) (open|on|running|shut|closed|off) from (\d{1,2}:\d\d) (?:until|to|till) (\d{1,2}:\d\d)(?:,? and (?:is |are )?(open|on|running|shut|closed|off) at all other times)?$"
        )
        .captures(s)
        {
            let state = running(c.get(2)?.as_str())?;
            let (from, to) = (clock(c.get(3)?.as_str())?, clock(c.get(4)?.as_str())?);
            if from >= to {
                return None;
            }
            for i in pick(&job.tank.devices, c.get(1)?.as_str())? {
                if let Some(other) = c.get(5) {
                    let slot = job.otherwise.get_mut(i)?;
                    if running(other.as_str())? == state || slot.is_some() {
                        return None;
                    }
                    *slot = Some(!state);
                }
                job.sets.push((from, i, state));
                job.sets.push((to, i, !state));
            }
        } else if let Some(c) = re!(
            r"^(.+?) (?:is|are) (opened|turned on|switched on|started|shut|closed|turned off|switched off|stopped) at (\d{1,2}:\d\d),? and (?:is |are )?(?:then )?(opened|turned on|switched on|started|shut|closed|turned off|switched off|stopped)(?: again)? at (\d{1,2}:\d\d)$"
        )
        .captures(s)
        {
            // "The drain is opened at 09:00 and shut again at 10:00."
            let who = pick(&job.tank.devices, c.get(1)?.as_str())?;
            for (word, time) in [(2, 3), (4, 5)] {
                let state = running(c.get(word)?.as_str())?;
                let at = clock(c.get(time)?.as_str())?;
                job.sets.extend(who.iter().map(|i| (at, *i, state)));
            }
        } else if let Some(c) = re!(r"^at (\d{1,2}:\d\d),? (.+)$").captures(s) {
            let at = clock(c.get(1)?.as_str())?;
            for piece in re!(r", and |, ").split(c.get(2)?.as_str()) {
                if job.state(piece, at).is_none() {
                    for part in piece.split(" and ") {
                        job.state(part, at)?;
                    }
                }
            }
        } else {
            let c = re!(r"^(.+) at (\d{1,2}:\d\d)$").captures(s)?;
            job.state(c.get(1)?.as_str(), clock(c.get(2)?.as_str())?)?;
        }
    }
    let start = job.start?;
    if !asked || !layout {
        return None;
    }
    let mut initial = Vec::new();
    let mut events = Vec::new();
    for i in 0..n {
        let mine: Vec<Event> = job.sets.iter().copied().filter(|e| e.1 == i).collect();
        if mine.is_empty() || mine.iter().any(|e| e.0 < start) {
            return None;
        }
        let later: Vec<Event> = mine.iter().copied().filter(|e| e.0 > start).collect();
        let mut stated = mine.iter().filter(|e| e.0 == start).map(|e| e.2);
        let first = stated.next();
        if stated.any(|s| Some(s) != first) {
            return None;
        }
        let otherwise = job.otherwise.get(i).copied().flatten();
        // "At all other times" leaves room for the one stated interval only.
        if otherwise.is_some() && later.len() > 2 {
            return None;
        }
        let earliest = later.iter().min_by_key(|e| e.0).map(|e| e.2);
        // A device first heard of when it is switched on was off until then.
        let state = first
            .or(otherwise)
            .or(earliest.filter(|on| *on).map(|_| false))?;
        if kept.contains(&i) && later.iter().any(|e| !e.2) {
            return None;
        }
        initial.push(state);
        events.extend(later);
    }
    let rates: Vec<Q> = job.tank.devices.iter().map(|d| d.1).collect();
    let (done, on) = finish(start, &rates, &initial, &events)?;
    if kept.iter().any(|i| on.get(*i) != Some(&true)) {
        return None;
    }
    hhmm(done.whole()?)
}
