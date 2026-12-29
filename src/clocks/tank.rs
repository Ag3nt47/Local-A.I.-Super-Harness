//! Second reader for a vessel filled and drained by devices that are
//! switched on and off at clock times.

use super::common::{Form, Q};
use super::devices::{flow_verb, vessel};
use super::flows::{assisted, lengths, same_time, someday, Part, Story, STEADY};
use super::lexicon::{DETERMINERS, SAFE};
use super::plain::{single, Leave, Page, Roster};
use super::read::{risky, Kind, Line, Tok};

pub(super) const ON: &[&str] = &[
    "open",
    "opened",
    "opens",
    "reopened",
    "reopens",
    "running",
    "runs",
    "ran",
    "run",
    "started",
    "starts",
    "start",
    "restarted",
    "flowing",
    "added",
    "adds",
    "unplugged",
    "unplugs",
];
pub(super) const OFF: &[&str] = &[
    "off", "shut", "shuts", "closed", "closes", "close", "stopped", "stops", "stop", "plugged",
    "plugs",
];
pub(super) const GOES: &[&str] = &[
    "stay",
    "stays",
    "stayed",
    "remain",
    "remains",
    "remained",
    "keep",
    "keeps",
    "kept",
    "left",
    "continue",
    "continues",
    "still",
    "work",
    "works",
    "working",
    "worked",
    "leave",
    "leaves",
    "leaving",
];
pub(super) const WORDS: &[&str] = &[
    "turned",
    "turns",
    "turn",
    "switched",
    "switches",
    "switch",
    "leave",
    "fill",
    "fills",
    "filled",
    "filling",
    "empty",
    "empties",
    "emptied",
    "emptying",
    "full",
    "alone",
    "flow",
    "flows",
    "water",
    "touched",
    "changed",
    "changes",
    "change",
    "occur",
    "occurs",
    "net",
    "inflows",
    "outflow",
    "outflows",
    "inflow",
    "drain",
    "drains",
    "becomes",
    "become",
    "operating",
    "supplied",
    "fed",
    "served",
    "drained",
    "begins",
    "begin",
    "by",
    "minus",
    "running",
    "several",
    "simultaneous",
    "cancel",
    "obvious",
    "moment",
    "nothing",
    "else",
    "further",
    "worker",
    "somebody",
    "someone",
    "then",
    "again",
    "say",
    "forgot",
    "forgotten",
    "noticed",
    "remembered",
    "realised",
    "realized",
    "saw",
    "timed",
    "checked",
    "finally",
    "stands",
    "stand",
    "found",
    "finds",
    "stayed",
    "starts",
    "started",
    "start",
    "began",
    "begins",
    "begin",
    "went",
    "put",
    "set",
    "feed",
    "feeds",
    "subtracted",
    "leaving",
    "taken",
    "away",
    "noticing",
    "lets",
    "let",
    "dry",
    "plug",
    "notices",
];

/// Words that can be the only thing telling two pumps apart.
const SORTS: &[&str] = &[
    "left", "right", "old", "new", "big", "small", "little", "long", "short", "first", "second",
    "other", "main", "upper", "lower", "top", "bottom", "hot", "cold",
];

/// "The old pump": a plain word that is part of the name here.
fn sorting(line: &Line, i: usize) -> bool {
    let led = matches!(line.before(i), "the" | "a" | "my" | "our" | "one" | "and") || i == 0;
    let noun = line.toks.get(i + 1).is_some_and(|t| {
        t.word()
            && !SAFE.contains(&t.text.as_str())
            && !WORDS.contains(&t.text.as_str())
            && !risky(&t.text)
    });
    led && noun
        && line.toks.get(i).is_some_and(|t| !t.stop)
        && SORTS.contains(&line.text(i))
        && flow_verb(line, i + 1).is_none()
}

fn naming(line: &Line, i: usize, tok: &Tok, tank: &str) -> bool {
    let text = tok.text.as_str();
    let coded = text.len() <= 3
        && text.bytes().any(|b| b.is_ascii_digit())
        && text.bytes().any(|b| b.is_ascii_alphabetic());
    let label =
        (text.len() == 1 && tok.cap) || matches!(tok.kind, Kind::Num(_) | Kind::Ord(_)) || coded;
    let known = SAFE.contains(&text)
        || WORDS.contains(&text) && !matches!(text, "drain" | "drains" | "filling" | "emptying")
        || ON.contains(&text)
        || OFF.contains(&text)
        || GOES.contains(&text)
        || risky(text);
    label
        || sorting(line, i)
        || (tok.word() && !known && text != tank && text.len() > 1 && flow_verb(line, i).is_none())
}

/// A sentence that says what is done first and by which device after each
/// length: the place of the length, the device's words, whether it fills.
fn by_device(line: &Line, tank: &str) -> Option<Vec<(usize, usize, usize, bool)>> {
    let span = |i: usize| matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Span(_)));
    let n = line.toks.len();
    let first = (0..n).find(|i| span(*i))?;
    let done = |i: usize| match line.text(i) {
        "filling" => Some(true),
        "emptying" | "draining" => Some(false),
        "fill" if line.before(i) == "to" => Some(true),
        "empty" | "drain" if line.before(i) == "to" => Some(false),
        _ => None,
    };
    let mut found = Vec::new();
    let mut fills: Option<bool> = None;
    for at in 0..n {
        if let Some(way) = done(at) {
            // Said once, before the lengths it belongs to.
            if at > first
                && !line
                    .toks
                    .get(at - 1)
                    .is_some_and(|t| t.stop || t.text == "and")
            {
                return None;
            }
            fills = Some(way);
        }
        if !span(at) {
            continue;
        }
        matches!(
            line.text(at + 1),
            "with" | "by" | "using" | "through" | "via" | "for"
        )
        .then_some(())?;
        let start = at + 2 + usize::from(matches!(line.text(at + 2), "the" | "a"));
        let end = (start..n)
            .find(|i| !line.toks.get(*i).is_some_and(|t| naming(line, *i, t, tank)))
            .unwrap_or(n);
        let end = (start..end)
            .find(|i| line.toks.get(*i).is_some_and(|t| t.stop))
            .map_or(end, |i| i + 1);
        (start < end).then_some(())?;
        found.push((at, start, end, fills?));
    }
    Some(found)
}

/// The devices and their rates from the sentences that give lengths of time.
fn rated(page: &mut Page, tank: &str) -> Option<(Roster, Vec<Q>)> {
    let mut roster = Roster { names: Vec::new() };
    let mut rates = Vec::new();
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        if lengths(page, l) == 0 {
            continue;
        }
        if page.text(l, 0) == "one day" {
            return None;
        }
        if line.clocks() > 0 {
            return None;
        }
        let n = line.toks.len();
        // "Filling the tank takes 6 hours by pump A alone and 9 by pump B".
        if let Some(told) = by_device(line, tank) {
            for (length, start, end, fills) in told {
                let Some(Kind::Span(q)) = page.tok(l, length).map(|t| t.kind.clone()) else {
                    return None;
                };
                let rate = Q::ONE.over(q).filter(|r| r.positive())?;
                roster.names.push(
                    page.lines
                        .get(l)?
                        .toks
                        .get(start..end)?
                        .iter()
                        .map(|t| t.text.clone())
                        .collect(),
                );
                rates.push(if fills { rate } else { Q::ZERO.minus(rate)? });
                page.mark(l, length, 1);
                page.mark(l, start, end - start);
            }
            continue;
        }
        let mut from = 0;
        let mut sign: Option<bool> = None;
        let mut marks: Vec<(usize, usize)> = Vec::new();
        for at in 0..n {
            let Some(Kind::Span(length)) = line.toks.get(at).map(|t| &t.kind) else {
                continue;
            };
            // Runs of naming words between the last length and this one.
            let mut runs: Vec<(usize, usize)> = Vec::new();
            let mut i = from;
            while i < at {
                let tok = line.toks.get(i)?;
                // "A tank ..." opens with an article; "A alone fills ..." names a device.
                let article = tok.text == "a"
                    && i == 0
                    && !matches!(
                        line.text(1),
                        "alone" | "fills" | "would" | "can" | "takes" | "needs" | "and"
                    );
                let lone_label = matches!(tok.kind, Kind::Num(_)) || article;
                if naming(line, i, tok, tank) && !lone_label {
                    let start = i;
                    while i < at && line.toks.get(i).is_some_and(|t| naming(line, i, t, tank)) {
                        i += 1;
                        if line.toks.get(i - 1).is_some_and(|t| t.stop) {
                            break;
                        }
                    }
                    runs.push((start, i));
                } else {
                    i += 1;
                }
            }
            // A device already known is only spoken of here ("with both inlets off").
            runs.retain(|run| match roster.mention(line, run.0) {
                Some((_, len)) if len == run.1 - run.0 => {
                    marks.push((run.0, len));
                    false
                }
                _ => true,
            });
            // "Two pipes: the upper pipe ...": a count of things names none.
            let several = runs.len() > 1;
            runs.retain(|run| {
                let before = run.0.checked_sub(1).and_then(|k| line.toks.get(k));
                !(several && before.is_some_and(|t| matches!(t.kind, Kind::Num(_))))
            });
            // "With the grate closed, the main pipe fills ...": how another
            // device stands meanwhile.
            runs.retain(|run| {
                let back = run.0
                    - usize::from(
                        run.0 > 0
                            && matches!(line.before(run.0), "the" | "neither" | "both" | "no"),
                    );
                let stands = matches!(
                    line.text(run.1),
                    "closed" | "shut" | "off" | "running" | "open" | "turned"
                );
                let aside = line.before(back) == "with" && stands;
                if aside {
                    marks.push((back - 1, run.1 + 1 - back + 1));
                }
                !aside
            });
            // "A hole in the base": where a device sits is not another one.
            let placed = |run: &(usize, usize)| {
                let mut k = run.0;
                while k > 0 && matches!(line.text(k - 1), "the" | "its" | "a" | "one") {
                    k -= 1;
                }
                k > 0
                    && matches!(
                        line.text(k - 1),
                        "in" | "at" | "near" | "of" | "beside" | "under" | "on"
                    )
            };
            if runs.len() > 1 {
                let first = runs.first().copied();
                runs.retain(|run| Some(*run) == first || !placed(run));
            }
            // The verb that follows the device, before or after the length.
            let first = runs.first()?.1;
            let verb = (first..at).find_map(|k| flow_verb(line, k).map(|f| (k, f)));
            let cut = verb.map_or(at, |v| v.0);
            let before: Vec<&(usize, usize)> = runs.iter().filter(|r| r.0 < cut).collect();
            let [run] = before.as_slice() else {
                return None;
            };
            let mut after = None;
            let mut k = at + 1;
            while verb.is_none() && k < n && !line.toks.get(k - 1).is_some_and(|t| t.stop) {
                if let Some(f) = flow_verb(line, k) {
                    after = Some((k, f));
                    break;
                }
                if matches!(line.toks.get(k).map(|t| &t.kind), Some(Kind::Span(_))) {
                    break;
                }
                k += 1;
            }
            // "... becomes empty in 30 hours": draining told as a state.
            let dries = (from..at).any(|k| {
                matches!(line.text(k), "empty" | "dry")
                    && matches!(
                        line.before(k),
                        "becomes" | "become" | "runs" | "run" | "goes"
                    )
            });
            // "..., conveyor B alone in 6 hours": the verb of the clause before.
            // It may be borrowed only where nothing speaks of emptying.
            let other = [
                "empty", "dry", "full", "out", "off", "away", "down", "low", "less", "back",
            ];
            let bare = (run.0..at).all(|k| {
                let text = line.text(k);
                let plain = SAFE.contains(&text) || WORDS.contains(&text);
                (run.0..run.1).contains(&k) || (plain && !other.contains(&text) && !risky(text))
            });
            let told = verb.or(after).map(|v| v.1).or(dries.then_some(false));
            let fills = told.or(sign.filter(|_| bare))?;
            sign = Some(fills);
            let name: Vec<String> = line
                .toks
                .get(run.0..run.1)?
                .iter()
                .map(|t| t.text.clone())
                .collect();
            let rate = Q::ONE.over(*length).filter(|r| r.positive())?;
            roster.names.push(name);
            rates.push(if fills { rate } else { Q::ZERO.minus(rate)? });
            marks.push((run.0, run.1 - run.0));
            marks.push((at, 1));
            if let Some((k, _)) = verb.or(after) {
                marks.push((k, 1));
            }
            from = at + 1;
        }
        // "..., and so would the new pump": the same rate again.
        let so = (from..n).find(|k| {
            line.text(*k) == "so"
                && matches!(
                    line.text(k + 1),
                    "would" | "will" | "can" | "could" | "does" | "do"
                )
        });
        if let Some(k) = so {
            let start = (k + 2..n)
                .find(|i| line.toks.get(*i).is_some_and(|t| naming(line, *i, t, tank)))?;
            let end = (start..n)
                .find(|i| !line.toks.get(*i).is_some_and(|t| naming(line, *i, t, tank)))
                .unwrap_or(n);
            (end == n).then_some(())?;
            roster.names.push(
                line.toks
                    .get(start..end)?
                    .iter()
                    .map(|t| t.text.clone())
                    .collect(),
            );
            rates.push(*rates.last()?);
            marks.push((start, end - start));
        }
        for (i, len) in marks {
            page.mark(l, i, len);
        }
    }
    // No name may be part of another: a mention must mean one device.
    let clash = roster.names.iter().enumerate().any(|(a, x)| {
        roster
            .names
            .iter()
            .enumerate()
            .any(|(b, y)| a != b && x.iter().all(|w| y.contains(w)))
    });
    (!clash && (1..=8).contains(&rates.len())).then_some((roster, rates))
}

/// Marks whoever handles a device: "her daughter unplugged the drain hole".
/// Without a device after the verb the word may itself be a device.
fn actors(page: &mut Page, roster: &Roster) {
    let mut found: Vec<String> = Vec::new();
    for l in 0..page.lines.len() {
        for i in 1..page.lines.get(l).map_or(0, |x| x.toks.len()) {
            let Some(line) = page.lines.get(l) else {
                return;
            };
            let led = matches!(
                line.before(i),
                "a" | "an" | "the" | "my" | "her" | "his" | "our" | "their"
            );
            let word = line.text(i);
            let known = SAFE.contains(&word)
                || WORDS.contains(&word)
                || ON.contains(&word)
                || OFF.contains(&word)
                || risky(word);
            let verb = line.text(i + 1);
            let handles = (ON.contains(&verb)
                || OFF.contains(&verb)
                || matches!(verb, "turned" | "turns" | "switched" | "switches"))
                && verb != "on"
                && verb != "off";
            let mut k = i + 2;
            while matches!(
                line.text(k),
                "on" | "off" | "the" | "both" | "up" | "down" | "a"
            ) {
                k += 1;
            }
            let object = matches!(line.text(k), "it" | "them") || roster.mention(line, k).is_some();
            if led
                && !known
                && handles
                && object
                && roster.mention(line, i).is_none()
                && line.toks.get(i).is_some_and(|t| t.word() && !t.stop)
            {
                found.push(word.to_string());
            }
        }
    }
    for l in 0..page.lines.len() {
        for i in 0..page.lines.get(l).map_or(0, |x| x.toks.len()) {
            if found.iter().any(|w| w == page.text(l, i)) {
                page.mark(l, i, 1);
            }
        }
    }
}

pub(super) fn tank(page: &mut Page) -> Option<String> {
    if page.form != Form::Clock || !page.lines.iter().any(|l| l.has("full")) {
        return None;
    }
    if !page.lines.iter().any(|l| l.spans() > 0) {
        return None;
    }
    someday(page);
    page.someday();
    let tank = vessel(&page.lines)?;
    let (roster, rates) = rated(page, &tank)?;
    page.phrases(&[
        "after that",
        "after which",
        "from then on",
        "from that moment on",
        "on its own",
        "on their own",
        "by itself",
        "as well",
        "at first",
        "the whole time",
        "nothing else was running",
        "nothing else is running",
        "nothing else running",
        "nothing else is open",
        "nothing else was open",
        "several are running",
        "several are open",
        "several run",
        "with the other two shut",
        "with the other two closed",
        "with the other two off",
        "with the other two turned off",
        "with the other one shut",
        "with the other one closed",
        "with the other one off",
        "with the other one turned off",
        "with the others shut",
        "with the others closed",
        "with the others off",
        "with the others turned off",
        "with the other shut",
        "with the other closed",
        "with the other off",
        "with the other turned off",
        "when nothing else is going",
        "when nothing else is running",
        "when nothing else is open",
        "when nothing else is on",
        "when nothing else is flowing",
        "if nothing else is going",
        "if nothing else is running",
        "if nothing else is open",
        "if nothing else is on",
        "if nothing else is flowing",
        "with nothing else is going",
        "with nothing else is running",
        "with nothing else is open",
        "with nothing else is on",
        "with nothing else is flowing",
        "while nothing else is going",
        "while nothing else is running",
        "while nothing else is open",
        "while nothing else is on",
        "while nothing else is flowing",
        "until now",
        "do not depend on how much water is in",
        "does not depend on how much water is in",
        "without a break",
        "without a pause",
        "without stopping",
        "without interruption",
        "without a stop",
        "not noticing that",
        "without noticing that",
        "by mistake",
        "by accident",
        "nothing was coming in",
        "nothing is coming in",
        "several flow",
    ]);
    page.phrases(STEADY);
    let label = |page: &Page, l: usize, i: usize| -> Option<(Part, usize)> {
        let line = page.lines.get(l)?;
        if page.marked(l, i) {
            return None;
        }
        if let Some(found) = same_time(page, l, i).filter(|_| !line.asks) {
            return Some(found);
        }
        let text = page.text(l, i);
        let next = page.text(l, i + 1);
        // "The two supply pipes": a counted kind, told apart by what it does.
        let count = match page.tok(l, i.wrapping_sub(1)).map(|t| &t.kind) {
            Some(Kind::Num(q)) => q.whole().and_then(|n| usize::try_from(n).ok()),
            _ => None,
        };
        let stranger = |w: &str| !SAFE.contains(&w) && !WORDS.contains(&w) && !risky(w);
        if let (Some(n), true, Some((found, len))) =
            (count, stranger(text), roster.mention(line, i + 1))
        {
            let fills = |on: bool| -> Vec<usize> {
                let sign = |p: &usize| rates.get(*p).is_some_and(|r| r.positive() == on);
                found.iter().copied().filter(sign).collect()
            };
            let (up, down) = (fills(true), fills(false));
            return Some(match (up.len() == n, down.len() == n) {
                (true, false) => (Part::Who(up), len + 1),
                (false, true) => (Part::Who(down), len + 1),
                _ => (Part::Vague, len + 1),
            });
        }
        if let Some((found, len)) = roster.mention(line, i) {
            // "The spare pump" is not the old pump the rates tell of.
            let lead = i
                .checked_sub(1)
                .and_then(|k| line.toks.get(k))
                .filter(|t| t.word() && !t.stop);
            let foreign = lead.is_some_and(|t| {
                let w = t.text.as_str();
                let known = SAFE.contains(&w)
                    || WORDS.contains(&w)
                    || ON.contains(&w)
                    || OFF.contains(&w)
                    || GOES.contains(&w);
                SORTS.contains(&w) && w != "left"
                    || !(known || t.cap || risky(w) || page.marked(l, i - 1))
            });
            if foreign {
                return Some((Part::Vague, len));
            }
            let last = page.text(l, i + len - 1);
            let grouped = matches!(
                page.text(l, i.wrapping_sub(1)),
                "both" | "all" | "neither" | "either" | "each" | "every" | "two" | "three"
            ) || matches!(page.text(l, i.wrapping_sub(2)), "both" | "all" | "the")
                && matches!(
                    page.tok(l, i.wrapping_sub(1)).map(|t| &t.kind),
                    Some(Kind::Num(_))
                );
            let plural = last.ends_with('s') && !roster.names.iter().flatten().any(|w| w == last);
            return Some(match found.as_slice() {
                [_] => (Part::Who(found), len),
                _ if grouped || plural => (Part::Who(found), len),
                _ => (Part::Vague, len),
            });
        }
        let words: Vec<&str> = (0..5).map(|k| page.text(l, i + k)).collect();
        let other = match words.as_slice() {
            ["at", "all" | "every" | "any", "other", "times" | "time", ..] => 4,
            ["the", "rest", "of", "the", "time"] => 5,
            ["all", "other", "times", ..] => 3,
            ["otherwise", ..] => 1,
            _ => 0,
        };
        if other > 0 {
            return Some((Part::Other, other));
        }
        let timed = matches!(page.tok(l, i + 1).map(|t| &t.kind), Some(Kind::Clock(_)));
        if matches!(text, "until" | "till") && timed {
            return None;
        }
        // "When several are running": no switch is thrown in such a sentence.
        let flowing = matches!(text, "running" | "runs" | "run" | "ran" | "flowing");
        let aside = ["it", "they", "them", "both", "each", "neither", "either"];
        let told = line.clocks() > 0
            || line.has_any(&aside)
            || (0..line.toks.len()).any(|k| roster.mention(line, k).is_some());
        let switch = flowing
            || ON.contains(&text)
            || OFF.contains(&text)
            || GOES.contains(&text)
            || text == "on";
        if switch && !told {
            return None;
        }
        // "I started with an empty vat": the story begins, no switch is thrown.
        let opening = matches!(
            text,
            "started" | "starts" | "start" | "began" | "begins" | "begin"
        );
        if opening && matches!(next, "with" | "out" | "off" | "empty" | "by") {
            return None;
        }
        // A plug in a drain shuts it; a pump that is unplugged stops.
        let plugs = matches!(text, "plugged" | "unplugged" | "plugs" | "unplugs");
        if plugs && (next == "in" || line.has_any(&["pump", "pumps"])) {
            return None;
        }
        let part = match text {
            "unplugged" | "unplugs" => Part::Pol(true),
            "plugged" | "plugs" => Part::Pol(false),
            "on" if matches!(
                page.text(l, i.wrapping_sub(1)),
                "turned" | "turns" | "switched" | "switches" | "turn" | "switch"
            ) =>
            {
                Part::Pol(true)
            }
            "on" if !DETERMINERS.contains(&next) || next == "at" || next == "from" => {
                Part::Pol(true)
            }
            _ if ON.contains(&text) => Part::Pol(true),
            _ if OFF.contains(&text) => Part::Pol(false),
            _ if GOES.contains(&text) => Part::Goes,
            "empty" => Part::Empty,
            "full" => Part::Done,
            "until" | "till" => Part::Until,
            "throughout" => Part::Ever,
            "before" if line.has("full") => Part::Until,
            "no" if matches!(next, "further" | "more" | "other") => return Some((Part::Neg, 2)),
            "not" | "never" | "no" | "neither" | "without" | "nothing" => Part::Neg,
            _ if text.ends_with("n't") => Part::Neg,
            _ => return None,
        };
        Some((part, 1))
    };
    let rated = (0..page.lines.len()).find(|l| lengths(page, *l) > 0)?;
    for l in 0..page.lines.len() {
        for i in 0..page.lines.get(l)?.toks.len() {
            // "Inflows minus the outflow": how rates combine, in a timeless sentence.
            let timeless = page
                .lines
                .get(l)
                .is_some_and(|x| x.clocks() + x.spans() == 0);
            // "The fish tank": the kind of vessel, when it is told more than once.
            let kind = page.text(l, i).to_string();
            let sort = |x: &Line| {
                (0..x.toks.len())
                    .filter(|k| x.text(*k) == kind && x.text(k + 1) == tank)
                    .count()
            };
            let plain =
                !risky(&kind) && !SAFE.contains(&kind.as_str()) && !WORDS.contains(&kind.as_str());
            if plain
                && page.text(l, i + 1) == tank
                && page.tok(l, i).is_some_and(|t| t.word() && !t.stop)
            {
                (page.lines.iter().map(sort).sum::<usize>() > 1 || l < rated).then_some(())?;
                page.mark(l, i, 1);
            }
            if page.text(l, i) == tank || (timeless && page.text(l, i) == "minus") {
                page.mark(l, i, 1);
            }
        }
    }
    actors(page, &roster);
    let named: Vec<String> = roster.names.iter().flatten().cloned().collect();
    let mut clash: Vec<&str> = [WORDS, ON, OFF, GOES].concat();
    clash.extend(named.iter().map(String::as_str));
    clash.retain(|w| *w != "water");
    page.purposes(&clash);
    let mut story = Story::default();
    let mut questions = Vec::new();
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        let bids = matches!(
            page.text(l, 0),
            "find" | "determine" | "calculate" | "state"
        );
        if line.asks || bids {
            questions.push(l);
        }
        if lengths(page, l) == 0 {
            story.line(page, l, &label)?;
        }
    }
    // One question: when the vessel is full, said outright or as "that moment".
    let [q] = questions.as_slice() else {
        return None;
    };
    let line = page.lines.get(*q)?;
    let when = line.has("when") || line.has_any(&["time", "moment"]);
    let outright = line.has("full") || line.has_any(&["fills", "fill"]);
    let pointed =
        line.has_any(&["that", "then", "this"]) && story.ends.contains(&q.wrapping_sub(1));
    if !when || !(outright || pointed) || line.has("empty") && line.spans() == 0 {
        return None;
    }
    // "A and B remain open throughout" speaks of the whole filling.
    let fills = i128::try_from(rates.iter().filter(|r| r.positive()).count()).ok()?;
    let all = i128::try_from(rates.len()).ok()?;
    page.counts(&[fills, all - fills, all]);
    // Whoever the opening sentences speak of may act later: "the farmer".
    let begun = page.lines.iter().position(|x| x.clocks() > 0).unwrap_or(0);
    let mut scene: Vec<String> = Vec::new();
    for l in 0..begun {
        if lengths(page, l) > 0 {
            continue;
        }
        for i in 0..page.lines.get(l)?.toks.len() {
            let tok = page.tok(l, i)?;
            let plain = tok.word()
                && !page.marked(l, i)
                && !risky(&tok.text)
                && !SAFE.contains(&tok.text.as_str());
            let acting = ON.contains(&tok.text.as_str())
                || OFF.contains(&tok.text.as_str())
                || GOES.contains(&tok.text.as_str());
            if plain && !acting && tok.text.len() > 3 {
                scene.push(tok.text.clone());
            }
        }
    }
    let leave = Leave {
        words: WORDS,
        strangers: false,
        kin: &scene,
        echo: false,
        strict: true,
        early: &[ON, OFF, GOES].concat(),
    };
    page.settled(&leave).then_some(())?;
    story.play(&rates)
}

/// Rates told of something other than one device and the one vessel.
pub(super) fn odd(page: &Page) -> bool {
    // "When would it be full with the drain shut?" asks about another story.
    let turned = |l: &Line| {
        l.asks
            && l.spans() == 0
            && l.toks.iter().any(|t| {
                OFF.contains(&t.text.as_str()) || matches!(t.text.as_str(), "with" | "alone")
            })
    };
    // "Pump 3 is also on": a thing with a label that nothing else speaks of.
    let labelled = |l: &Line, i: usize| {
        let label = |t: &Tok| matches!(t.kind, Kind::Num(_)) || t.cap && t.text.len() == 1;
        l.toks
            .get(i)
            .is_some_and(|t| t.word() && !t.stop && super::FLOWS.contains(&t.text.as_str()))
            && l.toks.get(i + 1).is_some_and(label)
    };
    let alone = |l: &Line, i: usize| {
        let (kind, name) = (single(l.text(i)), l.text(i + 1));
        let twins = page.lines.iter().map(|x| {
            (0..x.toks.len())
                .filter(|k| labelled(x, *k) && single(x.text(*k)) == kind && x.text(k + 1) == name)
                .count()
        });
        twins.sum::<usize>() < 2
            && page
                .lines
                .iter()
                .flat_map(|x| &x.toks)
                .filter(|t| t.text == name)
                .count()
                < 2
    };
    let stray = |l: &Line| (0..l.toks.len()).any(|i| labelled(l, i) && alone(l, i));
    // "There are two tanks to fill".
    let vessels = [
        "tanks",
        "cisterns",
        "vats",
        "tubs",
        "pools",
        "ponds",
        "barrels",
        "butts",
        "reservoirs",
        "basins",
        "troughs",
        "boilers",
        "hoppers",
    ];
    page.lines.iter().any(|l| l.has_any(&vessels))
        || assisted(page, &[WORDS, ON, OFF, GOES].concat())
        || page.lines.iter().any(|l| turned(l) || stray(l))
}
