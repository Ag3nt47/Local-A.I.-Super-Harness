//! Filling questions: devices that switch on and off at clock times until a
//! vessel is full. The running-total engine is shared with the work crews.

use super::common::{hhmm, Form, Q};
use super::devices::{devices, flow_verb, vessel, Devices, ASSUMED, SWITCH};
use super::read::{grounded, scan, timed, Item, Line, Problem, Val};
use super::words::HAPPENINGS;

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

/// The rate of each device from one sentence of filling and draining times.
fn flows(line: &Line, devices: &Devices, rates: &mut [Option<Q>]) -> Option<()> {
    let found = scan(line, SWITCH, |at| {
        if let Some(fills) = flow_verb(line, at) {
            return Some((if fills { 'f' } else { 'x' }, 1, Val::None));
        }
        // The vessel a rate starts from: `e` empty, `u` full.
        match line.text(at) {
            "empty" => return Some(('e', 1, Val::None)),
            "full" => return Some(('u', 1, Val::None)),
            word if word == devices.vessel => return Some((' ', 1, Val::None)),
            _ => {}
        }
        devices.mention(line, at)
    });
    // "If the other inlet is off" needs a device said to be off.
    let stated = found.shape.contains('0');
    let vouched: &[&str] = if stated {
        &["other", "others", "if"]
    } else {
        &[]
    };
    found.safe(line, vouched).then_some(())?;
    // "with both inlets off" only says that the stated time is a solo time.
    let mut items: Vec<&Item> = Vec::new();
    for item in &found.items {
        match item.kind {
            '1' => {}
            '0' => {
                let lead = (0..item.at)
                    .rev()
                    .find(|i| matches!(line.text(*i), "with" | "while" | "when" | "and" | "if"))?;
                let before = items.len();
                while items
                    .last()
                    .is_some_and(|m| "DG".contains(m.kind) && m.at > lead)
                {
                    items.pop();
                }
                (items.len() < before).then_some(())?;
            }
            _ => items.push(item),
        }
    }
    let mut fills: Option<bool> = None;
    let mut at = 0;
    while at < items.len() {
        // Each clause is one device, one length of time and at most one
        // verb; the time may come first ("it takes 5 hours for tap A").
        let (mut head, mut time, mut verb) = (None, None, None);
        let (mut dry, mut brim) = (false, false);
        while let Some(item) = items.get(at) {
            match item.kind {
                'D' if head.is_none() => head = Some(item),
                'd' if time.is_none() => time = item.q(),
                'D' | 'd' if head.is_some() && time.is_some() => break,
                'f' | 'x' if verb.is_none() => verb = Some(item.kind == 'f'),
                'e' => dry = true,
                'u' => brim = true,
                _ => return None,
            }
            at += 1;
        }
        fills = verb.or(fills);
        // Filling starts from empty and draining from full, never the reverse.
        if (fills? && brim) || (!fills? && dry) {
            return None;
        }
        let minutes = time.filter(|m| m.positive())?;
        let rate = Q::ONE.over(minutes)?;
        let slot = rates.get_mut(head?.index()?)?;
        if slot.is_some() {
            return None;
        }
        *slot = Some(if fills? { rate } else { Q::ZERO.minus(rate)? });
    }
    Some(())
}

#[derive(Default)]
struct Filling {
    start: Option<i128>,
    sets: Vec<Event>,
    otherwise: Vec<Option<bool>>,
    kept: Vec<usize>,
    asked: bool,
    /// The devices and state of the interval stated last.
    recent: Option<(Vec<usize>, bool)>,
    /// The clock time read last.
    said: Option<i128>,
    /// That time, when the sentence before gave no other.
    lone: Option<i128>,
}

impl Filling {
    /// Reads statements such as "pipe A is on, the drain is shut" that all
    /// hold at one minute.
    fn states(&mut self, items: &[&Item], at: i128) -> Option<()> {
        let shape: String = items.iter().map(|m| m.kind).collect();
        let forward = re!(r"^(?:E|[DGP]+[10])+$").is_match(&shape);
        if !forward && !re!(r"^(?:E|[10][DG]+)+$").is_match(&shape) {
            return None;
        }
        let (mut who, mut last): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
        let mut state = None;
        for item in items {
            match item.kind {
                'E' => {
                    if self.start.is_some_and(|s| s != at) {
                        return None;
                    }
                    self.start = Some(at);
                }
                'D' | 'G' => who.extend(item.list()),
                'P' => who.extend(last.iter().copied()),
                _ if forward => {
                    if who.is_empty() {
                        return None;
                    }
                    let on = item.kind == '1';
                    self.sets.extend(who.iter().map(|i| (at, *i, on)));
                    last = std::mem::take(&mut who);
                }
                _ => {
                    if let Some(on) = state.replace(item.kind == '1') {
                        self.sets.extend(who.drain(..).map(|i| (at, i, on)));
                    }
                }
            }
        }
        if let Some(on) = state {
            self.sets.extend(who.iter().map(|i| (at, *i, on)));
        }
        Some(())
    }

    fn fallback(&mut self, who: &[usize], state: bool, other: bool) -> Option<()> {
        for &i in who {
            let slot = self.otherwise.get_mut(i)?;
            if other == state || slot.is_some() {
                return None;
            }
            *slot = Some(other);
        }
        Some(())
    }

    /// One sentence without lengths of time.
    fn line(&mut self, lines: &[Line], line: &Line, index: usize, devices: &Devices) -> Option<()> {
        let said = self.said;
        let found = scan(line, SWITCH, |at| {
            if line.text(at) == devices.vessel {
                return Some((' ', 1, Val::None));
            }
            if line.text(at) == "it" {
                return Some(('P', 1, Val::None));
            }
            // "At that moment" is the time the sentence before gave.
            let again = line.text(at) == "at"
                && matches!(line.text(at + 1), "that" | "this")
                && matches!(line.text(at + 2), "moment" | "time" | "instant" | "point");
            if again {
                return Some(('@', 3, Val::N(said?)));
            }
            timed(line, at).or_else(|| devices.mention(line, at))
        });
        found.safe(line, &[]).then_some(())?;
        // The time of the sentence before, when it gave exactly one.
        let lone = self.lone.take();
        let stated = found.items.iter().rev().find(|m| "@<>&".contains(m.kind));
        self.said = stated.and_then(Item::n).or(self.said);
        let shape = found.shape.as_str();
        let all = |c: &regex::Captures, group: usize| -> Vec<usize> {
            let Some(m) = c.get(group) else {
                return Vec::new();
            };
            let part = found.items.get(m.start()..m.end()).unwrap_or(&[]);
            part.iter().flat_map(|item| item.list()).collect()
        };
        let time = |at: usize| found.get(at).and_then(|item| item.n());
        let on = |c: &regex::Captures, group: usize| c.get(group).map(|m| m.as_str() == "1");
        let times = shape.bytes().filter(|b| b"@<>&t".contains(b)).count();
        // Where something happens at a time, every word must be understood:
        // an unknown word there may be an event of its own.
        if times > 0 && !grounded(lines, line, &found, HAPPENINGS) {
            return None;
        }
        if times == 1 && shape.contains('@') {
            self.lone = self.said;
        }
        if times == 0 {
            if line.asks {
                let wh =
                    line.has("when") || (line.has("what") && line.has_any(&["time", "moment"]));
                let fits = re!(r"^P?F$").is_match(shape) && wh && !self.asked;
                self.asked = true;
                return (fits && grounded(lines, line, &found, &["full"])).then_some(());
            }
            if let Some(c) = re!(r"^(?:([DG]+)1|([DG]+)!0|(Z)0)uP?F$").captures(shape) {
                self.kept.extend((1..=3).flat_map(|g| all(&c, g)));
                return Some(());
            }
            if re!(r"^(?:#?[DG])*#[DG](?:#?[DG])*$").is_match(shape) {
                // "two feed pipes and one outlet" must agree with the devices.
                let mut count = None;
                for item in &found.items {
                    match (item.kind, count.take()) {
                        ('#', None) => count = Some(item.n()),
                        (_, Some(n)) => {
                            (n == i128::try_from(item.list().len()).ok()).then_some(())?
                        }
                        _ => {}
                    }
                }
                return Some(());
            }
            if let Some(c) = re!(r"^(?:O([DG]*)P?([10])|([DG]*)P?([10])O)$").captures(shape) {
                // "At all other times it is shut" speaks of the interval just given.
                let (who, state) = self.recent.take()?;
                let named: Vec<usize> = all(&c, 1).into_iter().chain(all(&c, 3)).collect();
                (named.is_empty() || named == who).then_some(())?;
                return self.fallback(&who, state, on(&c, 2).or(on(&c, 4))?);
            }
            // An opening sentence may simply introduce the devices.
            // "At 07:00 the pool is empty; the left tap is opened ...": a
            // sentence of states right after a single time shares that time.
            let states = re!(r"^(?:[DGP]+[10])+$|^(?:[10][DG]+)+$").is_match(shape);
            let dangling = found
                .rest(line)
                .any(|w| matches!(w, "at" | "from" | "until"));
            if let (true, false, Some(at)) = (states, dangling, lone) {
                let items: Vec<&Item> = found.items.iter().collect();
                return self.states(&items, at);
            }
            let devices_only = shape.bytes().all(|b| b"DGFE#P".contains(&b));
            if index == 0 && shape.contains(['D', 'G']) && devices_only {
                return Some(());
            }
            let idle = shape.bytes().all(|b| b"10EF".contains(&b));
            return (idle && (index == 0 || line.has_any(ASSUMED))).then_some(());
        }
        if let Some(c) = re!(r"^([DG]+)([10])<[>&](?:P?([10])O|OP?([10]))?$")
            .captures(shape)
            .or_else(|| re!(r"^<[>&]([DG]+)([10])(?:P?([10])O|OP?([10]))?$").captures(shape))
        {
            let lead = shape.find('<')?;
            let (from, to) = (time(lead)?, time(lead + 1)?);
            let (who, state) = (all(&c, 1), on(&c, 2)?);
            (from < to).then_some(())?;
            match on(&c, 3).or(on(&c, 4)) {
                Some(other) => self.fallback(&who, state, other)?,
                None => self.recent = Some((who.clone(), state)),
            }
            for i in who {
                self.sets.push((from, i, state));
                self.sets.push((to, i, !state));
            }
            return Some(());
        }
        if times == 1 && shape.contains('@') {
            // One time speaks for the whole sentence only from its start or
            // its end, or right after "the tank is empty".
            let place = shape.find('@')?;
            let edge = place == 0
                || place + 1 == shape.len()
                || shape.get(..place) == Some("E")
                || shape.ends_with('F');
            edge.then_some(())?;
            let at = time(place)?;
            let rest: Vec<&Item> = found.items.iter().filter(|m| m.kind != '@').collect();
            let kinds: String = rest.iter().map(|m| m.kind).collect();
            // "... and stays on until the tank is full" may close the sentence.
            let kept = re!(r"^(.*[DG]1)P?1uP?F$").captures(&kinds);
            let body = kept
                .as_ref()
                .and_then(|c| c.get(1))
                .map_or(kinds.len(), |m| m.end());
            self.states(rest.get(..body)?, at)?;
            if kept.is_some() {
                let last = rest
                    .get(..body)?
                    .iter()
                    .rev()
                    .find(|m| "DG".contains(m.kind))?;
                self.kept.extend(last.list());
            }
            return Some(());
        }
        if let Some(c) = re!(r"^(?:[DGP]*[10]@)+(?:P?([10])O|OP?([10]))?$").captures(shape) {
            let (mut who, mut state): (Vec<usize>, Option<bool>) = (Vec::new(), None);
            let (mut fresh, mut first) = (true, None);
            for item in &found.items {
                match item.kind {
                    'D' | 'G' => {
                        if !fresh {
                            who.clear();
                        }
                        who.extend(item.list());
                        fresh = true;
                    }
                    '1' | '0' => state = Some(item.kind == '1'),
                    '@' => {
                        let (at, state) = (item.n()?, state.take()?);
                        if who.is_empty() {
                            return None;
                        }
                        first = first.or(Some(state));
                        self.sets.extend(who.iter().map(|i| (at, *i, state)));
                        fresh = false;
                    }
                    _ => {}
                }
            }
            if let Some(other) = on(&c, 1).or(on(&c, 2)) {
                // The stated interval is the stretch between the two times.
                (shape.matches('@').count() == 2).then_some(())?;
                self.fallback(&who, first?, other)?;
            }
            return Some(());
        }
        if re!(r"^(?:@(?:[DG]+[10])+)+$").is_match(shape) {
            let mut group: Vec<&Item> = Vec::new();
            let mut at = None;
            for item in &found.items {
                if item.kind == '@' {
                    if let Some(at) = at {
                        self.states(&group, at)?;
                    }
                    group.clear();
                    at = item.n();
                } else {
                    group.push(item);
                }
            }
            return self.states(&group, at?);
        }
        None
    }
}

/// When a vessel fed and drained by switched devices is full.
pub(super) fn cistern(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    let full = lines.iter().any(|l| l.has("full"));
    if problem.form != Form::Clock || !full || !lines.iter().any(|l| l.spans() > 0) {
        return None;
    }
    let devices = devices(lines, vessel(lines)?)?;
    let n = devices.names.len();
    let mut rates = vec![None; n];
    let mut job = Filling {
        otherwise: vec![None; n],
        ..Filling::default()
    };
    for (index, line) in lines.iter().enumerate() {
        match (line.spans() > 0, line.clocks() > 0) {
            (true, false) => flows(line, &devices, &mut rates)?,
            (false, _) => job.line(lines, line, index, &devices)?,
            (true, true) => return None,
        }
    }
    let rates: Vec<Q> = rates.into_iter().collect::<Option<_>>()?;
    let start = job.start?;
    if !job.asked {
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
        if job.kept.contains(&i) && later.iter().any(|e| !e.2) {
            return None;
        }
        initial.push(state);
        events.extend(later);
    }
    let (done, on) = finish(start, &rates, &initial, &events)?;
    if job.kept.iter().any(|i| on.get(*i) != Some(&true)) {
        return None;
    }
    hhmm(done.whole()?)
}
