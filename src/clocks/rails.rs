//! Second reader for two trains that leave opposite ends of a line and
//! pass each other, one or both halting on the way.

use super::common::{hhmm, Form, Q};
use super::motion::{passing, Path, Train};
use super::plain::{proper_names, Leave, Page, Roster};
use super::read::{named, Kind, Line, Tok};
use super::vet::around;

const LEAVING: &[&str] = &[
    "leaves", "leave", "left", "departs", "depart", "departed", "sets", "set", "pulls", "pulled",
    "starts", "start", "started", "begins", "heads",
];
const PASSING: &[&str] = &[
    "pass", "passes", "passing", "meet", "meets", "meeting", "cross", "crosses",
];
pub(super) const WORDS: &[&str] = &[
    "travelled",
    "travels",
    "travel",
    "nowhere",
    "bound",
    "stood",
    "stands",
    "departed",
    "train",
    "trains",
    "railway",
    "rail",
    "line",
    "track",
    "tracks",
    "double-track",
    "twin-track",
    "separate",
    "direction",
    "directions",
    "opposite",
    "leaves",
    "leave",
    "left",
    "departs",
    "depart",
    "departed",
    "sets",
    "set",
    "pulls",
    "pulled",
    "starts",
    "start",
    "started",
    "begins",
    "heads",
    "heading",
    "bound",
    "halts",
    "halt",
    "stops",
    "stop",
    "stopping",
    "stands",
    "stood",
    "stand",
    "held",
    "sat",
    "sits",
    "away",
    "joined",
    "joins",
    "join",
    "connects",
    "connect",
    "runs",
    "run",
    "ran",
    "running",
    "travels",
    "travel",
    "travelling",
    "traveling",
    "continues",
    "continue",
    "continued",
    "carries",
    "carried",
    "carry",
    "proceeds",
    "proceed",
    "resumes",
    "resume",
    "goes",
    "again",
    "off",
    "out",
    "pass",
    "passes",
    "passing",
    "meet",
    "meets",
    "cross",
    "station",
    "stations",
    "towns",
    "cities",
    "distance",
    "doing",
    "drives",
    "drive",
    "driving",
    "moving",
    "towards",
    "express",
    "freight",
    "goods",
    "passenger",
    "another",
    "length",
    "apart",
    "km",
    "anywhere",
    "trip",
    "journey",
    "route",
    "be",
    "lies",
    "lie",
    "kept",
    "its",
    "covered",
    "covering",
    "onward",
    "siding",
    "junction",
    "loop",
    "signal",
    "platform",
    "crossing",
    "bridge",
    "viaduct",
    "tunnel",
    "village",
    "depot",
    "yard",
    "linked",
    "link",
    "links",
    "connected",
    "connecting",
    "continuing",
    "proceeding",
    "resuming",
    "waiting",
    "reading",
    "between",
    "lying",
    "laid",
    "built",
    "served",
    "dual",
    "twin",
    "double",
    "side",
    "parallel",
    "mail",
    "coal",
    "ore",
    "slow",
    "fast",
    "local",
    "sleeper",
    "night",
    "day",
    "regional",
    "intercity",
    "steam",
    "electric",
    "diesel",
    "tram",
    "trams",
    "reach",
    "reaches",
    "non-stop",
    "nonstop",
    "short",
    "halting",
    "special",
    "two",
    "gone",
    "wanted",
];

struct Run {
    train: Train,
    to: Option<usize>,
    /// Speeds and halts in the order they are told.
    told: Vec<Result<Q, (Q, Q)>>,
}

pub(super) fn rails(page: &mut Page) -> Option<String> {
    if page.form != Form::Clock {
        return None;
    }
    page.someday();
    let speedy = |l: &super::read::Line| l.toks.iter().any(|t| matches!(t.kind, Kind::Speed(..)));
    if !page.lines.iter().any(speedy) {
        return None;
    }
    let all = proper_names(&page.lines);
    let mut runs: Vec<Run> = Vec::new();
    let mut roster = Roster { names: Vec::new() };
    let mut now: Option<usize> = None;
    let mut length: Option<Q> = None;
    let mut metric: Option<bool> = None;
    let mut asked = 0;
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        let n = line.toks.len();
        let kinds: Vec<Kind> = line.toks.iter().map(|t| t.kind.clone()).collect();
        let is = |i: usize, f: fn(&Kind) -> bool| kinds.get(i).is_some_and(f);
        let clocks: Vec<usize> = (0..n)
            .filter(|i| is(*i, |k| matches!(k, Kind::Clock(_))))
            .collect();
        let spans: Vec<usize> = (0..n)
            .filter(|i| is(*i, |k| matches!(k, Kind::Span(_))))
            .collect();
        let dists: Vec<usize> = (0..n)
            .filter(|i| is(*i, |k| matches!(k, Kind::Dist(..))))
            .collect();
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
        let mut marks: Vec<(usize, usize)> = places.iter().map(|p| (p.0, p.1)).collect();
        // The place a distance is measured from: "55 km from Norwick".
        let marker = |d: usize| {
            places.iter().find(|p| {
                let gap: Vec<&str> = (d + 1..p.0).map(|k| page.text(l, k)).collect();
                matches!(
                    gap.as_slice(),
                    ["from" | "after" | "beyond" | "past"] | ["out", "of"] | ["from", "the"]
                )
            })
        };
        for d in dists.iter().filter(|d| marker(**d).is_some()) {
            marks.push((d + 1, 1));
        }
        // One train per departure time; a sentence with two is cut between them.
        let cut = match clocks.as_slice() {
            [a, b] => Some((a + 1..*b).find(|k| {
                page.text(l, *k) == "and" || page.tok(l, k - 1).is_some_and(|t| t.stop)
            })?),
            [] | [_] => None,
            _ => return None,
        };
        for (k, at) in clocks.iter().enumerate() {
            let (from, to) = match (cut, k) {
                (Some(c), 0) => (0, c),
                (Some(c), _) => (c, n),
                _ => (0, n),
            };
            let Some(Kind::Clock(leaves)) = kinds.get(*at) else {
                return None;
            };
            let (mut origin, mut dest): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
            for p in places.iter().filter(|p| p.0 >= from && p.0 < to) {
                let measured = dists.iter().any(|d| marker(*d).is_some_and(|m| m.0 == p.0));
                let mut back = p.0;
                while back > from && matches!(page.text(l, back - 1), "the" | "out") {
                    back -= 1;
                }
                let lead = if back > from {
                    page.text(l, back - 1)
                } else {
                    ""
                };
                if measured {
                    continue;
                }
                if matches!(lead, "from" | "of" | "in") || LEAVING.contains(&lead) {
                    origin.push(p.2);
                } else if matches!(lead, "for" | "to" | "towards" | "toward") {
                    dest.push(p.2);
                }
            }
            origin.dedup();
            dest.dedup();
            let to_place = match dest.as_slice() {
                [] => None,
                [one] => Some(*one),
                _ => return None,
            };
            let from_place = match (origin.as_slice(), to_place) {
                ([one], _) => *one,
                ([], Some(d)) if all.len() == 2 => 1 - d,
                _ => return None,
            };
            // The train's name: the words just before the verb of leaving.
            let verb = (from..to).find(|k| LEAVING.contains(&page.text(l, *k)));
            let mut name: Vec<String> = Vec::new();
            if let Some(v) = verb {
                let mut k = v;
                while k > from && name.len() < 3 {
                    k -= 1;
                    let tok = page.tok(l, k)?;
                    let text = tok.text.as_str();
                    let label = (text.len() == 1 && tok.cap && name.is_empty())
                        || matches!(tok.kind, Kind::Ord(_) | Kind::Num(_));
                    let plain = tok.word() && !tok.proper() && !tok.stop;
                    let glue = matches!(
                        text,
                        "the" | "a" | "an" | "my" | "our" | "and" | "at" | "then" | "also"
                    );
                    if !(label || (plain && !glue && text.len() > 1)) {
                        break;
                    }
                    name.insert(0, text.to_string());
                    marks.push((k, 1));
                }
            }
            roster.names.push(name);
            runs.push(Run {
                train: Train {
                    from: from_place,
                    leaves: *leaves,
                    speed: Q::ZERO,
                    halts: Vec::new(),
                    nonstop: false,
                },
                to: to_place,
                told: Vec::new(),
            });
            marks.push((*at, 1));
            // What the sentence says up to the next departure belongs to this train.
            now = Some(runs.len() - 1);
            let halt = spans.iter().find(|s| **s >= from && **s < to);
            for i in from..to {
                tell(
                    page,
                    l,
                    i,
                    &kinds,
                    runs.get_mut(now?)?,
                    &mut metric,
                    halt.is_some(),
                    &mut marks,
                    &places,
                    from,
                    to,
                )?;
            }
        }
        if clocks.is_empty() {
            // A train spoken of by name takes over; otherwise the last one goes on.
            let mut i = 0;
            let mut named_here = None;
            while i < n.min(6) {
                if let Some((found, len)) = roster.mention(line, i) {
                    if let [one] = found.as_slice() {
                        named_here = Some(*one);
                        marks.push((i, len));
                        break;
                    }
                }
                i += 1;
            }
            let data = !spans.is_empty()
                || (0..n).any(|i| is(i, |k| matches!(k, Kind::Speed(..))))
                || line.has_any(&["non-stop", "nonstop", "stop", "stops", "stopping"]);
            if spans.is_empty() && !dists.is_empty() {
                // A distance with no halt beside it is the length of the line.
                for d in &dists {
                    let Some(Kind::Dist(q, m)) = kinds.get(*d) else {
                        return None;
                    };
                    if metric.replace(*m).is_some_and(|x| x != *m)
                        || length.replace(*q).is_some_and(|x| x != *q)
                    {
                        return None;
                    }
                    marks.push((*d, 1 + usize::from(page.text(l, d + 1) == "apart")));
                }
            }
            if data {
                if let Some(one) = named_here {
                    now = Some(one);
                }
                let halt = !spans.is_empty();
                for i in 0..n {
                    tell(
                        page,
                        l,
                        i,
                        &kinds,
                        runs.get_mut(now?)?,
                        &mut metric,
                        halt,
                        &mut marks,
                        &places,
                        0,
                        n,
                    )?;
                }
            }
        } else if spans.is_empty() {
            // "... leaves Orde at 09:15 for Penn, 400 km away".
            for d in &dists {
                let Some(Kind::Dist(q, m)) = kinds.get(*d) else {
                    return None;
                };
                if metric.replace(*m).is_some_and(|x| x != *m)
                    || length.replace(*q).is_some_and(|x| x != *q)
                {
                    return None;
                }
                marks.push((*d, 1 + usize::from(page.text(l, d + 1) == "apart")));
            }
        }
        let asks =
            line.asks || matches!(page.text(l, 0), "find" | "calculate" | "determine" | "time");
        if asks && line.has_any(PASSING) {
            asked += 1;
        }
        for (i, len) in marks {
            page.mark(l, i, len);
        }
    }
    let [a, b] = runs.as_mut_slice() else {
        return None;
    };
    let length = length?;
    if asked != 1 || a.train.from == b.train.from {
        return None;
    }
    if a.to.is_some_and(|t| t != b.train.from) || b.to.is_some_and(|t| t != a.train.from) {
        return None;
    }
    for run in [&mut *a, &mut *b] {
        // The first thing told of a train is its speed; a speed told after
        // a halt is the speed it goes on at.
        let mut told = run.told.iter();
        let Some(Ok(first)) = told.next() else {
            return None;
        };
        run.train.speed = *first;
        let mut current = *first;
        let mut open = false;
        for item in told {
            match item {
                Ok(speed) => {
                    if open {
                        run.train.halts.last_mut()?.2 = Some(*speed);
                        current = *speed;
                        open = false;
                    } else if *speed != current {
                        return None;
                    }
                }
                Err((mark, pause)) => {
                    run.train.halts.push((*mark, *pause, None));
                    open = true;
                }
            }
        }
        if run.train.nonstop && !run.train.halts.is_empty() {
            return None;
        }
        if !run.train.speed.positive() || run.train.halts.iter().any(|h| !h.1.positive()) {
            return None;
        }
    }
    page.counts(&[2]);
    page.purposes(WORDS);
    // "The express had left at 06:15": told, not supposed.
    for l in 0..page.lines.len() {
        for i in 1..page.lines.get(l)?.toks.len() {
            let told = matches!(
                page.text(l, i + 1),
                "left" | "departed" | "set" | "started" | "already"
            );
            if page.text(l, i) == "had" && told {
                page.mark(l, i, 1);
            }
        }
    }
    page.phrases(&[
        "double-track",
        "twin-track",
        "double track",
        "each other",
        "one another",
        "the other track",
        "the other direction",
        "the other way",
        "the other line",
        "per direction",
        "after which",
        "after that",
        "after the waiting",
        "after the wait",
        "after the stop",
        "after the halt",
    ]);
    let leave = Leave {
        words: WORDS,
        strangers: false,
        kin: &[],
        echo: true,
        strict: false,
        early: &[],
    };
    page.settled(&leave).then_some(())?;
    let (one, other) = (Path::of(&a.train, length)?, Path::of(&b.train, length)?);
    hhmm(passing(&one, &other, length)?.whole()?)
}

/// Reads one token of what is told about a train.
#[allow(clippy::too_many_arguments)]
fn tell(
    page: &Page,
    l: usize,
    i: usize,
    kinds: &[Kind],
    run: &mut Run,
    metric: &mut Option<bool>,
    halting: bool,
    marks: &mut Vec<(usize, usize)>,
    places: &[(usize, usize, usize)],
    from: usize,
    to: usize,
) -> Option<()> {
    let text = page.text(l, i);
    match kinds.get(i)? {
        Kind::Speed(q, m) => {
            if metric.replace(*m).is_some_and(|x| x != *m) {
                return None;
            }
            run.told.push(Ok(*q));
            marks.push((i, 1));
        }
        Kind::Span(pause) => {
            // A halt: its length and how far along the line it is.
            let mut near = (from..to).filter(|k| matches!(kinds.get(*k), Some(Kind::Dist(..))));
            let d = near.next()?;
            near.next().is_none().then_some(())?;
            ((from..to)
                .filter(|k| matches!(kinds.get(*k), Some(Kind::Span(_))))
                .count()
                == 1)
                .then_some(())?;
            let Some(Kind::Dist(q, m)) = kinds.get(d) else {
                return None;
            };
            if metric.replace(*m).is_some_and(|x| x != *m) {
                return None;
            }
            let after = page.text(l, d + 1);
            let place = places.iter().find(|p| {
                let gap: Vec<&str> = (d + 1..p.0).map(|k| page.text(l, k)).collect();
                matches!(
                    gap.as_slice(),
                    ["from" | "after" | "beyond" | "past"] | ["out", "of"] | ["from", "the"]
                )
            });
            let lead = page.text(l, d.wrapping_sub(1));
            let own = matches!(
                lead,
                "after"
                    | "covered"
                    | "gone"
                    | "done"
                    | "travelled"
                    | "run"
                    | "travelling"
                    | "traveling"
                    | "covering"
                    | "running"
            );
            match place {
                Some(p) if p.2 == run.train.from => {}
                // Measured from the far end: left for the first reader.
                Some(_) => return None,
                None if own && !matches!(after, "from" | "before" | "short" | "of") => {}
                None => return None,
            }
            if lead == "after" {
                marks.push((d - 1, 1));
            }
            run.told.push(Err((*q, *pause)));
            marks.push((i, 1));
            marks.push((d, 1));
        }
        Kind::Word => {
            let next = page.text(l, i + 1);
            let denied = matches!(
                text,
                "no" | "not" | "never" | "without" | "doesn't" | "nowhere"
            ) && (i + 1..(i + 4).min(to)).any(|k| {
                matches!(
                    page.text(l, k),
                    "stop"
                        | "stops"
                        | "stopping"
                        | "halt"
                        | "halts"
                        | "halting"
                        | "pausing"
                        | "pause"
                        | "break"
                )
            });
            if denied || matches!(text, "non-stop" | "nonstop") {
                run.train.nonstop = true;
                marks.push((i, 1));
            }
            let halted =
                halting && matches!(text, "except" | "wait" | "waits" | "pause" | "pauses");
            let onward = text == "before"
                && matches!(
                    next,
                    "going"
                        | "continuing"
                        | "carrying"
                        | "resuming"
                        | "moving"
                        | "proceeding"
                        | "setting"
                );
            // "Apart from a 13-minute halt".
            let aside = halting && text == "apart" && next == "from";
            if halted || onward || aside {
                marks.push((i, 1));
            }
        }
        _ => {}
    }
    Some(())
}

/// A departure told with a word of arriving, or stops of no stated length.
pub(super) fn odd(page: &Page) -> bool {
    // "Two trains run from each other", "leaves Holm past Yarrow".
    let away = |line: &Line| {
        (0..line.toks.len()).any(|i| {
            let text = line.text(i);
            (matches!(text, "from" | "past" | "beyond")
                && line.text(i + 1) == "each"
                && line.text(i + 2) == "other"
                && line.spans() == 0
                && !matches!(line.before(i), "apart" | "km" | "away"))
                || (matches!(text, "past" | "beyond")
                    && line.toks.get(i + 1).is_some_and(Tok::proper))
                || (matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Dist(..)))
                    && matches!(
                        line.text(i + 1),
                        "wide" | "high" | "deep" | "north" | "south" | "east" | "west" | "tall"
                    ))
                || (matches!(text, "detour" | "bridge" | "height")
                    && line.toks.get(i).is_some_and(|t| !t.cap))
        })
    };
    // "The first train does not stop", when a halt is told: which train?
    let ranked = |line: &Line| {
        let denied = line
            .toks
            .iter()
            .any(|t| matches!(t.text.as_str(), "not" | "never" | "no") || t.text.ends_with("n't"));
        denied
            && line.spans() == 0
            && !line.asks
            && line.has_any(&["stop", "stops", "halt", "halts"])
            && (0..line.toks.len()).any(|i| {
                matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Ord(_)))
                    && line.text(i + 1) == "train"
            })
            && !line.toks.iter().any(|t| matches!(t.kind, Kind::Clock(_)))
    };
    if page.lines.iter().any(|line| away(line) || ranked(line)) {
        return true;
    }
    let halting = [
        "stop", "stops", "stopping", "halt", "halts", "halting", "calls", "calling", "pauses",
    ];
    page.lines.iter().any(|line| {
        let timed = line.toks.iter().enumerate().any(|(i, t)| {
            matches!(t.kind, Kind::Clock(_)) && !around(line, i).iter().any(|w| LEAVING.contains(w))
        });
        let resting = !line.asks
            && line.spans() == 0
            && (0..line.toks.len()).any(|i| {
                let denied = (1..=3).any(|b| {
                    let w = i.checked_sub(b).map_or("", |k| line.text(k));
                    matches!(w, "no" | "not" | "never" | "without" | "any" | "nowhere")
                        || w.ends_with("n't")
                });
                let kind = matches!(line.text(i + 1), "train" | "trains" | "nowhere")
                    || matches!(line.before(i), "a" | "the" | "this" | "that");
                halting.contains(&line.text(i)) && !denied && !kind
            });
        timed || resting
    })
}
