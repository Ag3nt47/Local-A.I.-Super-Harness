//! Calendar and timetable solvers use whole minutes. Named weekdays
//! are offset from Monday, with rollover at 24:00.
use super::*;
pub(super) fn day(s: &str) -> Option<i128> {
    DAYS.iter()
        .position(|name| name.eq_ignore_ascii_case(s))
        .map(|n| n as i128)
}
pub(super) fn clock(s: &str) -> Option<i128> {
    let (h, m) = s.split_once(':')?;
    if ![h, m]
        .iter()
        .all(|v| v.len() == 2 && v.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some(uint(h).filter(|&n| n < 24)? * 60 + uint(m).filter(|&n| n < 60)?)
}

use Answer::{Dated, Minute, Whole};
pub(super) fn solve(facts: &[&str], ask: &str) -> Option<Answer> {
    let has = |word: &str| facts.iter().any(|s| s.contains(word));
    if has("clock") || has("watch") {
        return drift(facts, ask);
    }
    if has(" every ") && has("starting at") {
        return common_departure(facts, ask);
    }
    if has(" every ") {
        return latest_departure(facts, ask);
    }
    if has("ahead of ") || has("behind ") {
        return timezone(facts, ask);
    }
    if has("parallel") || has("simultaneously") {
        return parallel(facts, ask);
    }
    calendar(facts, ask)
}

fn mins(n: &str, u: &str) -> Option<i128> {
    let x = if matches!(n, "a" | "an") {
        SCALE
    } else {
        fixed(n)?
    };
    let factor = match u {
        "h" | "hour" | "hours" | "hr" | "hrs" => 60,
        "m" | "min" | "minutes" | "minute" | "mins" => 1,
        _ => return None,
    };
    exact_div(x * factor, SCALE)
}

fn duration(s: &str) -> Option<i128> {
    let s = s.replace(" and ", " ");
    let words = s.split_ascii_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        [n, u] => mins(n, u),
        [x, u, y, v] if u.starts_with('h') && v.starts_with('m') => Some(mins(x, u)? + mins(y, v)?),
        _ => None,
    }
}

// Convert a reading back to elapsed real minutes with a rational clock rate.
// Avoid approximating a nonintegral answer where only HH:MM was requested.
fn drift(facts: &[&str], ask: &str) -> Option<Answer> {
    let [baseline, speed] = bind(facts, [&[], &["gains ", "loses "]])?;
    let [set, start] = parse!(
        baseline,
        r"((?:(?:a|the|my|our) )?(?:[a-z]+ )?(?:clock|watch)) (?:is set correctly|was set correctly|is correct|shows the correct time|is synchronized) at ([0-9:]+)"
    )?;
    let [drifter, sign, amount, unit, base, period] = parse!(
        speed,
        r"(it|the clock|the watch) (gains|loses) ([a-z0-9.]+) (minutes?|seconds?) (?:every|per|each) ",
        r"((?:(?:[0-9.]+|two|three|four|five|six|half) )?)(?:real |actual )?(hours?|days?)(?: at a (?:steady|constant) rate)?"
    )?;
    let [read, end] = parse!(
        ask,
        r"when (it|the clock|the watch) (?:first )?(?:reads|shows|displays) ([0-9:]+),? what is the (?:actual|correct|real) time"
    )?;
    // The device that drifts must be the one that was set and is read.
    if !actor(set) || ![drifter, read].iter().all(|who| refers(who, set)) {
        return None;
    }
    let base = match base.trim() {
        "" => SCALE,
        "half" => SCALE / 2,
        n => measure(n)?,
    } * if period.starts_with("day") {
        86400
    } else {
        3600
    };
    let offset = measure(amount)? * if unit.starts_with("minute") { 60 } else { 1 };
    let rate = if sign == "gains" {
        base + offset
    } else {
        base - offset
    };
    let start = clock(start)?;
    let displayed = (clock(end)? - start).rem_euclid(1440);
    if rate <= 0 || displayed == 0 {
        return None;
    }
    Some(Minute(start + exact_div(displayed * base, rate)?))
}

fn common_departure(facts: &[&str], ask: &str) -> Option<Answer> {
    let [cycles, window] = bind(facts, [&["every "], &[]])?;
    let [movers, action, patterns] = parse!(
        cycles,
        r"((?:[a-z]+ ){1,3})(start|leave|depart|run|begin|arrive) (every .+)"
    )?;
    if !plain(movers) {
        return None;
    }
    let mut streams = Vec::new();
    for clause in patterns.split(" and ") {
        let [interval, unit, site, start] = parse!(
            clause,
            r"every ([a-z0-9.]+) (hours?|minutes?)((?: (?:at|on|from) (?:[a-z]+ ){1,5})?) ?starting at ([0-9:]+)"
        )?;
        let step = mins(interval, unit)?;
        // "On weekdays" and "on Sundays" are not two platforms.
        let known = site.is_empty()
            || site
                .trim()
                .split_once(' ')
                .is_some_and(|(_, name)| place(name));
        if step < 1 || !known {
            return None;
        }
        streams.push((clock(start)?, step));
    }
    if !(2..=8).contains(&streams.len()) {
        return None;
    }
    let [coverage] = parse!(
        window,
        r"(?:both|all)(?: schedules| services| routes)? (?:run|operate|continue) (?:all |throughout the )(morning|afternoon|evening|day)"
    )?;
    if window.starts_with("both") && streams.len() != 2 {
        return None;
    }
    let (start, end) = match coverage {
        "day" => (0, 1440),
        "morning" => (0, 720),
        "afternoon" => (720, 1080),
        "evening" => (1080, 1440),
        _ => return None,
    };
    let [inclusive, threshold, who, event] = parse!(
        ask,
        r"(?:at what time|when) (after|at or after) (noon|midnight|[0-9:]+) do ((?:[a-z]+ ){1,4})first ([a-z]+) (?:simultaneously|together|at the same time)"
    )?;
    // Every service that was introduced must be asked about, not some of them.
    let who = who.trim();
    let named = match who.split_once(' ') {
        Some(("both", rest)) if streams.len() == 2 => rest,
        Some(("the" | "all", rest)) => rest.strip_prefix("the ").unwrap_or(rest),
        _ => who,
    };
    let all = matches!(named, "they" | "services" | "schedules" | "routes" | "all")
        || named == "both" && streams.len() == 2
        || movers.trim().rsplit(' ').next() == Some(named);
    if event != action || !all {
        return None;
    }
    let threshold = match threshold {
        "noon" => 720,
        "midnight" => 0,
        t => clock(t)?,
    };
    let t = threshold + i128::from(inclusive == "after");
    if t < start {
        return None;
    }
    (t..end)
        .find(|&t| {
            streams
                .iter()
                .all(|&(initial, period)| t >= initial && (t - initial) % period == 0)
        })
        .map(Minute)
}

fn latest_departure(facts: &[&str], ask: &str) -> Option<Answer> {
    let [departures, journey, boarding] = bind(facts, [&[" every "], &[], &[" board "]])?;
    let [service, first, period, unit] = parse!(
        departures,
        r"([a-z]+) (?:leave|depart|start) at ([0-9:]+)(?:,| and)? every ([a-z0-9.]+) (minutes?|hours?)(?: thereafter| after that)?"
    )?;
    let [a, u, origin, station, b, v, ride, c, w, arrival] = parse!(
        journey,
        r"(?:i|we|you) (?:need|take|allow) ([a-z0-9.]+) (minutes?|hours?) to (?:walk|drive|cycle|travel) from (?:the )?([a-z]+) to (?:the )?([a-z]+), ",
        r"([a-z0-9.]+) (minutes?|hours?) on (?:the )?([a-z]+),? and (?:an? )?([a-z0-9.]+)[- ](minutes?|hours?) (?:walk|ride|drive|trip) to (?:the )?([a-z]+)"
    )?;
    let [where_board] = parse!(
        boarding,
        r"(?:i|we|you) can board (?:as soon as|when) (?:i|we|you) reach (?:the )?([a-z]+)"
    )?;
    let [dest, deadline, leave] = parse!(
        ask,
        r"to (?:arrive at|reach|get to) (?:the )?([a-z]+) by ([0-9:]+),? (?:when is|what is) the latest(?: time)? (?:i|we|you) can leave (?:the )?([a-z]+)"
    )?;
    if !(same(service, ride) || service == "buses" && ride == "bus")
        || arrival != dest
        || where_board != station
        || leave != origin
    {
        return None;
    }
    let first = clock(first)?;
    let step = mins(period, unit)?;
    let slack = clock(deadline)? - mins(b, v)? - mins(c, w)? - first;
    if slack < 0 || step == 0 {
        return None;
    }
    let latest = first + slack / step * step - mins(a, u)?;
    (latest >= 0).then_some(Minute(latest))
}

fn timezone(facts: &[&str], ask: &str) -> Option<Answer> {
    let [departure, zone, connection] =
        bind(facts, [&[" on "], &["ahead of ", "behind "], &[" after "]])?;
    let [start, weekday, trip] = parse!(
        departure,
        r"(?:(?:my|our|a|the) )?[a-z]+ (?:leaves|departs|starts) at ([0-9:]+) on ([a-z]+) and (?:lasts|takes) ([a-z0-9. ]+)"
    )?;
    let [change, direction] = parse!(
        zone,
        r"(?:the )?(?:destination|arrival city)(?: time)? is ([a-z0-9. ]+) (ahead of|behind) (?:the )?(?:origin|departure city|departure point)(?: throughout)?"
    )?;
    let [wait] = parse!(
        connection,
        r"(?:my|our|the) (?:connecting|next) [a-z]+ (?:leaves|departs|starts) ([a-z0-9. ]+) after (?:arrival|landing)"
    )?;
    let [] = parse!(
        ask,
        r"(?:when|at what time) does (?:it|the connection|the connecting [a-z]+) (?:leave|depart|start) in (?:local time at the destination|destination local time)"
    )?;
    let zone = duration(change)?;
    if zone > 26 * 60 {
        return None;
    }
    Some(Dated(
        day(weekday)? * 1440
            + clock(start)?
            + duration(trip)?
            + duration(wait)?
            + if direction == "behind" { -zone } else { zone },
    ))
}

// Two clock-independent stages share a working calendar. Holidays are
// individual closures, not a permanent change to the recurring weekly hours.
fn calendar(facts: &[&str], ask: &str) -> Option<Answer> {
    let [jobs, schedule, start, exceptions @ ..] = facts else {
        return None;
    };
    let [work, t1, t2, last] = parse!(
        jobs,
        r"((?:[a-z]+ ){1,4})(?:requires|needs|takes) ([a-z0-9. ]+) of [a-z]+ followed (?:immediately )?by ([a-z0-9. ]+) of ([a-z]+)"
    )?;
    let [site, a, b, from, to, other] = parse!(
        schedule,
        r"both (?:steps|stages|tasks|phases) (?:run|operate|work) only during ([a-z]+) hours[:,] ([0-9:]+) to ([0-9:]+) ",
        r"([a-z]+) (?:through|to) ([a-z]+),? pausing (?:when|whenever) the ([a-z]+) closes"
    )?;
    if site != other || !actor(work) {
        return None;
    }
    let [weekday, at] = parse!(
        start,
        r"(?:work|the job|the process|processing) (?:starts|begins) (?:on )?([a-z]+) at ([0-9:]+)"
    )?;
    let [target] = parse!(
        ask,
        r"when (?:does|will) (?:the )?([a-z]+) (?:finish|end|complete)"
    )?;
    if last != target && !matches!(target, "job" | "process" | "work") {
        return None;
    }
    let (opening, closing, from, to) = (clock(a)?, clock(b)?, day(from)?, day(to)?);
    let (first, at) = (day(weekday)?, clock(at)?);
    if closing <= opening {
        return None;
    }
    let mut holidays = Vec::new();
    for closure in exceptions {
        let [closed, exception] = parse!(
            closure,
            r"(?:the )?([a-z]+) (?:will be|is) closed (?:all|all of|on) ([a-z]+)"
        )?;
        if closed != site {
            return None;
        }
        holidays.push(first + (day(exception)? - first).rem_euclid(7));
    }
    let mut remaining = duration(t1)? + duration(t2)?;
    if remaining <= 0 {
        return None;
    }
    for d in first..first + 730 {
        let open = (d - from).rem_euclid(7) <= (to - from).rem_euclid(7) && !holidays.contains(&d);
        let t = if d == first { at } else { opening };
        if d == first && (!open || t < opening || t >= closing) {
            return None;
        }
        if !open {
            continue;
        }
        let available = closing - t;
        if remaining <= available {
            return Some(Dated(d * 1440 + t + remaining));
        }
        remaining -= available;
    }
    None
}

const COMPLETE: [&str; 9] = [
    "up",
    "done",
    "complete",
    "completed",
    "finished",
    "ready",
    "over",
    "installed",
    "built",
];

/// Whether `state` says that the work named by `verb` is over.
fn finished(verb: &str, state: &str) -> bool {
    const IRREGULAR: [(&str, &str); 12] = [
        ("lay", "laid"),
        ("build", "built"),
        ("hang", "hung"),
        ("dig", "dug"),
        ("put", "put"),
        ("cut", "cut"),
        ("set", "set"),
        ("fit", "fitted"),
        ("make", "made"),
        ("sew", "sewn"),
        ("wind", "wound"),
        ("write", "written"),
    ];
    COMPLETE.contains(&state)
        || IRREGULAR.contains(&(verb, state))
        || state
            .strip_suffix("ed")
            .is_some_and(|stem| stem == verb || verb.strip_suffix('e') == Some(stem))
        || state.strip_suffix("ied").is_some()
            && verb.strip_suffix('y') == state.strip_suffix("ied")
}

// Critical path with a common predecessor and a delay on one branch only.
fn parallel(facts: &[&str], ask: &str) -> Option<Answer> {
    let [initial, jobs, wait] = bind(
        facts,
        [
            &[],
            &["parallel", "simultaneously"],
            &[" need ", " needs ", " require "],
        ],
    )?;
    let [lead, root, total] = parse!(
        initial,
        r"((?:[a-z]+ ){0,4})([a-z]+) (?:takes|requires) ([a-z0-9. ]+)"
    )?;
    let [begun, act, a, ta, act2, b, tb] = parse!(
        jobs,
        r"once ([a-z ]+), (?:separate|different|independent) (?:crews|groups|teams|workers) can ",
        r"([a-z]+) (?:the )?([a-z]+) in ([a-z0-9. ]+) and ([a-z]+) (?:the )?([a-z]+) in ([a-z0-9. ]+),? (?:working )?(?:in parallel|simultaneously)"
    )?;
    let [branch, delay, finish] = parse!(
        wait,
        r"(?:the )?([a-z]+) (?:then )?(?:need|needs|require|requires) ([a-z0-9. ]+) to ([a-z]+)"
    )?;
    let [unit, source, left, state, right, done] = parse!(
        ask,
        r"how many (minutes|hours) from (?:starting|beginning) (?:the )?([a-z]+) until both (?:the )?([a-z]+) (?:are|is) ([a-z]+) ",
        r"and (?:the )?([a-z]+) ([a-z]+),? (?:at the earliest|at minimum)"
    )?;
    // The crews wait for the whole of the first step, and the question waits
    // for the whole of theirs.
    let subject = begun
        .rsplit_once(' ')
        .filter(|(_, end)| COMPLETE.contains(end))
        .and_then(|(rest, _)| rest.rsplit_once(' '))
        .filter(|(_, verb)| matches!(*verb, "is" | "are"))?
        .0;
    let subject = subject.strip_prefix("the ").unwrap_or(subject);
    let verb = if a == left { act } else { act2 };
    let step = format!("{lead}{root}")
        .replace(" the ", " ")
        .replace(" a ", " ");
    if !matches!(subject, "it" | "they" | "this" | "that") && subject != root
        || ![step.as_str(), act, act2].into_iter().all(plain)
        || !finished(verb, state)
        || a == b
        || source != root
        || !(a == left && b == right || a == right && b == left)
        || branch != right
        || done != finish
    {
        return None;
    }
    let delay = duration(delay)?;
    let ends = |job: &str, duration_min: i128| duration_min + if branch == job { delay } else { 0 };
    let time = duration(total)? + ends(a, duration(ta)?).max(ends(b, duration(tb)?));
    Some(Whole(exact_div(time, mins("1", unit)?)?))
}
