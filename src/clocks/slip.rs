//! Second reader for two clocks that drift at fixed rates: one is put
//! right when the other shows a given time, and its reading is asked for
//! when the other shows a later time.

use super::common::{hhmm, Form, Q};
use super::flows::STEADY;
use super::lexicon::SAFE;
use super::plain::{Leave, Page, Roster};
use super::read::{risky, Kind, Line};

const GAINS: &[&str] = &["gains", "gain", "gaining", "gained"];
const LOSES: &[&str] = &["loses", "lose", "losing", "lost"];
const READS: &[&str] = &[
    "shows",
    "show",
    "showed",
    "showing",
    "reads",
    "read",
    "reading",
    "says",
    "said",
    "indicates",
    "indicated",
    "displays",
    "displayed",
];
const RESETS: &[&str] = &[
    "reset",
    "resets",
    "correct",
    "corrects",
    "corrected",
    "right",
    "true",
    "correctly",
    "accurate",
    "synced",
    "synchronised",
    "synchronized",
];
const CASES: &[&str] = &[
    "clock",
    "watch",
    "timer",
    "chronometer",
    "timepiece",
    "clocks",
    "watches",
];
pub(super) const WORDS: &[&str] = &[
    "gains",
    "gain",
    "gaining",
    "gained",
    "loses",
    "lose",
    "losing",
    "lost",
    "shows",
    "show",
    "showed",
    "showing",
    "shown",
    "reads",
    "read",
    "reading",
    "says",
    "said",
    "indicates",
    "indicated",
    "displays",
    "displayed",
    "set",
    "sets",
    "put",
    "puts",
    "reset",
    "resets",
    "correct",
    "corrects",
    "corrected",
    "right",
    "true",
    "real",
    "actual",
    "adjusted",
    "synchronised",
    "synchronized",
    "correctly",
    "runs",
    "run",
    "running",
    "ran",
    "fast",
    "slow",
    "watch",
    "watches",
    "timer",
    "timers",
    "chronometer",
    "chronometers",
    "alone",
    "carries",
    "carry",
    "carried",
    "continues",
    "continue",
    "continued",
    "keeps",
    "back",
    "touch",
    "touched",
    "untouched",
    "left",
    "change",
    "changed",
    "unchanged",
    "old",
    "former",
    "wall",
    "number",
    "school",
    "teacher",
    "laboratory",
    "pocket",
    "accurate",
    "hour",
    "indicate",
    "display",
    "say",
    "read",
    "hang",
    "hangs",
    "tower",
    "station",
    "synced",
    "sync",
    "owned",
    "owns",
    "own",
    "cheap",
    "homework",
    "quite",
    "owner",
    "travellers",
    "keeper",
    "hung",
    "leaving",
    "carrying",
    "wearing",
    "started",
    "off",
    "window",
    "instruments",
    "instrument",
    "measured",
    "against",
    "tests",
    "testing",
    "under",
    "test",
    "error",
    "rate",
    "determined",
    "correction",
    "adjustment",
    "alteration",
    "unaffected",
    "unaltered",
    "bother",
    "bothered",
    "touches",
    "kept",
    "reach",
    "leaves",
    "leave",
    "touching",
];

/// Whether a token can be part of a dial's name.
fn naming(line: &Line, at: usize, started: bool) -> bool {
    let Some(tok) = line.toks.get(at) else {
        return false;
    };
    let text = tok.text.as_str();
    // "The fast clock" is a name; "runs fast" is not.
    if matches!(text, "fast" | "slow") && !CASES.contains(&line.text(at + 1)) {
        return false;
    }
    // "The first gains ...": a dial known by its place in the telling.
    let placed = matches!(tok.kind, Kind::Ord(_)) && line.before(at) == "the";
    let numbered = started && matches!(tok.kind, Kind::Num(_) | Kind::Ord(_));
    let label = (text.len() == 1 && tok.cap) || numbered || placed;
    // Words the leftover check knows that may still be part of a dial's name.
    let plain = [
        "wall",
        "pocket",
        "school",
        "laboratory",
        "old",
        "fast",
        "slow",
    ]
    .contains(&text);
    let known = SAFE.contains(&text) || (WORDS.contains(&text) && !plain) || risky(text);
    // "The big clock": a plain word that tells one dial from the other.
    let sorted = ["big", "small", "little", "new", "upper", "lower"].contains(&text)
        && (CASES.contains(&line.text(at + 1)) || line.text(at + 1) == "one");
    label
        || sorted
        || (tok.word() && (CASES.contains(&text) || tok.proper() || !known) && text.len() > 1)
}

pub(super) fn slip(page: &mut Page) -> Option<String> {
    if page.form != Form::Clock {
        return None;
    }
    // A dial set to agree with the other one is another problem.
    let agreeing = ["match", "matches", "agree", "agrees", "equal", "identical"];
    let same = |l: &Line| {
        let shared = |i: usize| {
            matches!(
                l.text(i + 1),
                "time" | "reading" | "as" | "hour" | "minute" | "thing"
            )
        };
        (0..l.toks.len()).any(|i| l.text(i) == "same" && shared(i))
    };
    if page.lines.iter().any(|l| l.has_any(&agreeing) || same(l)) {
        return None;
    }
    let drifting = |w: &str| GAINS.contains(&w) || LOSES.contains(&w);
    let off = |l: &Line| {
        (0..l.toks.len()).any(|i| matches!(l.text(i), "fast" | "slow") && l.text(i + 1) == "by")
    };
    if !page
        .lines
        .iter()
        .any(|l| off(l) || l.toks.iter().any(|t| drifting(&t.text)))
    {
        return None;
    }
    page.someday();
    page.phrases(STEADY);
    // "The baker sets both right": whoever does it is no clock.
    let mut hands: Vec<String> = Vec::new();
    for line in &page.lines {
        for (i, tok) in line.toks.iter().enumerate().skip(1) {
            let led = matches!(
                line.before(i),
                "the" | "a" | "an" | "my" | "his" | "her" | "our" | "their"
            );
            let acts = matches!(
                line.text(i + 1),
                "sets" | "set" | "puts" | "put" | "resets" | "corrects" | "corrected"
            ) && matches!(
                line.text(i + 2),
                "both" | "the" | "them" | "it" | "his" | "her" | "its"
            );
            let new = !CASES.contains(&tok.text.as_str())
                && !SAFE.contains(&tok.text.as_str())
                && !risky(&tok.text);
            if led && acts && new && tok.word() && !tok.stop {
                hands.push(tok.text.clone());
            }
        }
    }
    for hand in &hands {
        page.phrase(&[hand]);
    }
    // Each stated rate names its dial: the words just before the verb.
    let mut roster = Roster { names: Vec::new() };
    let mut rates: Vec<Q> = Vec::new();
    let mut again: Vec<(usize, usize, bool)> = Vec::new();
    let mut restated: Vec<Q> = Vec::new();
    let mut last_run: Option<Vec<String>> = None;
    for l in 0..page.lines.len() {
        let n = page.lines.get(l)?.toks.len();
        let mut floor = 0;
        for i in 0..n {
            let text = page.text(l, i);
            let by = matches!(text, "fast" | "slow") && page.text(l, i + 1) == "by";
            // "Runs 12 minutes fast per true hour".
            let led = i.checked_sub(1).filter(|k| {
                matches!(text, "fast" | "slow")
                    && matches!(page.tok(l, *k).map(|t| &t.kind), Some(Kind::Span(_)))
                    && matches!(
                        page.text(l, i + 1),
                        "per" | "in" | "every" | "each" | "for" | "an"
                    )
            });
            if !drifting(text) && !by && led.is_none() {
                continue;
            }
            let up = GAINS.contains(&text) || text == "fast";
            // The amount: "exactly 6 minutes during each real hour".
            let mut k = i + 1;
            while matches!(
                page.text(l, k),
                "exactly" | "by" | "precisely" | "a" | "steady"
            ) {
                k += 1;
            }
            if let Some(back) = led {
                k = back;
            }
            let Some(Kind::Span(amount)) = page.tok(l, k).map(|t| t.kind.clone()) else {
                again.push((l, i, up));
                continue;
            };
            let mut end = k + 1 + usize::from(led.is_some());
            if led.is_some() {
                page.mark(l, k, 1);
            }
            let hourly = loop {
                match (page.text(l, end), page.tok(l, end).map(|t| &t.kind)) {
                    ("hour", _) => break true,
                    (_, Some(Kind::Span(q))) => break Q::int(60) == Some(*q),
                    (
                        "in" | "every" | "each" | "per" | "for" | "during" | "real" | "true"
                        | "actual" | "of" | "an" | "a",
                        _,
                    ) => end += 1,
                    _ => break false,
                }
            };
            hourly.then_some(())?;
            // The dial: the nearest run of naming words before the verb.
            let line = page.lines.get(l)?;
            let mut stop = i;
            while stop > floor && !naming(line, stop - 1, false) {
                stop -= 1;
            }
            let mut start = stop;
            while start > floor && naming(line, start - 1, true) {
                start -= 1;
            }
            while start < stop && !naming(line, start, false) {
                start += 1;
            }
            // "Watch number one": a number can close the name.
            while stop < i && start < stop {
                let next = line.toks.get(stop)?;
                let closes =
                    next.text == "number" || matches!(next.kind, Kind::Num(_) | Kind::Ord(_));
                if !closes {
                    break;
                }
                stop += 1;
            }
            let mut name: Vec<String> = line
                .toks
                .get(start..stop)?
                .iter()
                .map(|t| t.text.clone())
                .collect();
            let per = amount.over(Q::int(60)?)?;
            let rate = if up { per } else { Q::ZERO.minus(per)? };
            let known = roster
                .mention(line, start)
                .filter(|(_, len)| *len == stop - start)
                .map(|(found, _)| found);
            page.mark(l, i, end + 1 - i);
            floor = end + 1;
            // "..., and continues to lose 3 minutes": said again of the same dial.
            let onward = [
                "continues",
                "continue",
                "continued",
                "keeps",
                "kept",
                "carries",
                "carried",
                "goes",
                "went",
                "still",
            ];
            let apart = (stop..i).any(|k| {
                onward.contains(&page.text(l, k)) || page.tok(l, k).is_some_and(|t| t.stop)
            });
            let pronoun = (stop..i).any(|k| page.text(l, k) == "it") || name.is_empty();
            if (pronoun || apart) && roster.names.len() >= 2 {
                // "... and afterwards it carries on losing 5 minutes per hour".
                restated.push(rate);
                continue;
            }
            if name.is_empty() {
                // "It gains ...": the dial the sentence before spoke of.
                name = last_run.clone()?;
            }
            if let Some([known]) = known.as_deref() {
                (rates.get(*known) == Some(&rate) && !pronoun).then_some(())?;
                continue;
            }
            if roster.names.contains(&name) || name.iter().all(|w| CASES.contains(&w.as_str())) {
                return None;
            }
            rates.push(rate);
            roster.names.push(name);
        }
        // The last dial-like run of this sentence, for an "it" in the next.
        let line = page.lines.get(l)?;
        let mut run: Vec<String> = Vec::new();
        let mut best: Option<Vec<String>> = None;
        for (k, tok) in line.toks.iter().enumerate() {
            if naming(line, k, !run.is_empty()) {
                run.push(tok.text.clone());
            } else if !run.is_empty() {
                if run.iter().any(|w| !CASES.contains(&w.as_str())) {
                    best = Some(std::mem::take(&mut run));
                }
                run.clear();
            }
        }
        last_run = best.or(last_run);
    }
    if roster.names.len() != 2 {
        return None;
    }
    // Mentions, readings, the setting time and the one dial that is put right.
    let mut readings: Vec<(usize, i128, bool, usize)> = Vec::new();
    let mut set = None;
    let mut reset: Vec<usize> = Vec::new();
    let mut spared: Vec<usize> = Vec::new();
    let mut asked: Vec<usize> = Vec::new();
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        let n = line.toks.len();
        let mut mentions: Vec<(usize, usize, usize)> = Vec::new();
        let mut i = 0;
        while i < n {
            match roster.mention(line, i) {
                Some((found, mut len)) => {
                    // "The green clock": a dial known by its colour alone.
                    if CASES.contains(&line.text(i + len)) {
                        len += 1;
                    }
                    if let [one] = found.as_slice() {
                        mentions.push((i, len, *one));
                    }
                    i += len;
                }
                None => i += 1,
            }
        }
        let fixing = line.has_any(RESETS);
        let mut reader: Option<usize> = None;
        let mut marks: Vec<(usize, usize)> = mentions.iter().map(|m| (m.0, m.1)).collect();
        for i in 0..n {
            let Some(Kind::Clock(shown)) = line.toks.get(i).map(|t| &t.kind) else {
                continue;
            };
            let said = READS.contains(&page.text(l, i.wrapping_sub(1)));
            let subject = mentions.iter().rev().find(|m| m.0 + m.1 + 1 == i);
            match (said, subject) {
                (true, Some(m)) => {
                    readings.push((m.2, *shown, fixing, l));
                    reader = Some(m.0);
                }
                (true, None) => return None,
                (false, _) => {
                    // The time both were set: "both ... correct ... at 07:00".
                    let both = line.has("both") || line.toks.iter().any(|t| t.text == "two");
                    if !both || !fixing || set.replace(*shown).is_some() {
                        return None;
                    }
                }
            }
            marks.push((i, 1));
        }
        for m in &mentions {
            if Some(m.0) == reader {
                continue;
            }
            let word = |k: usize| page.text(l, k);
            let no = |w: &str| w == "not" || w.ends_with("n't");
            // A denial belongs to a mention only within the same clause.
            let (from, to) = page.clause(l, m.0);
            // "... leaving the hall clock as it was", "but left the gold one alone".
            let let_be = |w: &str| matches!(w, "leaving" | "left" | "leave" | "leaves");
            let before = (1..=3).find(|b| {
                m.0 >= from + *b
                    && (no(word(m.0 - b))
                        || matches!(word(m.0 - b), "nothing" | "never" | "without")
                        || (*b <= 2 && let_be(word(m.0 - b))))
            });
            // "No correction is made to the black timer".
            let fixes = |w: &str| {
                matches!(
                    w,
                    "correction"
                        | "adjustment"
                        | "change"
                        | "alteration"
                        | "adjustments"
                        | "changes"
                )
            };
            let before = before.or_else(|| {
                (1..=6)
                    .find(|b| m.0 >= from + *b && word(m.0 - b) == "no" && fixes(word(m.0 - b + 1)))
            });
            let after = (0..3).find(|a| {
                let w = word(m.0 + m.1 + a);
                m.0 + m.1 + a < to
                    && !(m.0 + m.1..m.0 + m.1 + a).any(|k| matches!(word(k), "but" | "and"))
                    && (no(w) || (w == "left" && *a <= 1))
            });
            // "A correction was made to the black timer": told as a noun, and
            // not denied, it is not a story this reader follows.
            if before.is_none()
                && line
                    .toks
                    .iter()
                    .any(|t| matches!(t.text.as_str(), "correction" | "adjustment" | "alteration"))
            {
                return None;
            }
            if let Some(b) = before {
                spared.push(m.2);
                marks.push((m.0 - b, 1));
            } else if let Some(a) = after {
                spared.push(m.2);
                marks.push((m.0 + m.1 + a, 1));
            } else if reader.is_some() && fixing {
                reset.push(m.2);
            } else if reader.is_some() || line.asks {
                asked.push(m.2);
            }
        }
        // "Joan put both right": who did it tells nothing.
        for i in 0..n {
            let hand = page
                .tok(l, i)
                .is_some_and(|t| t.proper() && t.text.len() > 1);
            let deed = matches!(
                page.text(l, i + 1),
                "put" | "puts" | "set" | "sets" | "reset" | "resets" | "corrected" | "corrects"
            );
            if hand && deed && fixing && !mentions.iter().any(|m| (m.0..m.0 + m.1).contains(&i)) {
                marks.push((i, 1));
            }
        }
        for (i, len) in marks {
            page.mark(l, i, len);
        }
    }
    reset.dedup();
    asked.dedup();
    let ([fixed], [(a, first, true, _), (b, second, false, at)]) = (reset.as_slice(), {
        readings.sort_by_key(|r| !r.2);
        readings.as_slice()
    }) else {
        return None;
    };
    let (fixed, other, set) = (*fixed, *a, set?);
    // The question may follow the sentence that gives the later reading.
    if asked.is_empty() {
        let next = page.lines.get(at + 1).filter(|line| line.asks)?;
        let mut found_at: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < next.toks.len() {
            match roster.mention(next, i) {
                Some((found, len)) => {
                    if let [one] = found.as_slice() {
                        asked.push(*one);
                        found_at.push((i, len));
                    }
                    i += len;
                }
                None => i += 1,
            }
        }
        for (i, len) in found_at {
            page.mark(at + 1, i, len);
        }
    }
    if a != b || fixed == other || asked != [fixed] || spared.contains(&fixed) {
        return None;
    }
    // A rate said again must be the rate first stated for the dial put right.
    let pace = |d: usize| rates.get(d).copied();
    if restated.iter().any(|r| Some(*r) != pace(fixed)) {
        return None;
    }
    for (l, i, up) in again {
        (pace(fixed)?.positive() == up).then_some(())?;
        page.mark(l, i, 1);
    }
    page.counts(&[2]);
    page.phrases(&[
        "after which",
        "after that",
        "as before",
        "since then",
        "the other",
        "later that day",
        "later that evening",
        "later that night",
        "later that afternoon",
        "from then on",
        "an hour",
        "former rate",
        "old rate",
        "per true hour",
        "per real hour",
        "per hour",
    ]);
    let leave = Leave {
        words: WORDS,
        strangers: false,
        kin: &[],
        echo: false,
        strict: true,
        early: &[],
    };
    page.settled(&leave).then_some(())?;
    // True time passes at one minute per minute; a dial at one plus its rate.
    let (set_q, first_q, second_q) = (Q::int(set)?, Q::int(*first)?, Q::int(*second)?);
    if !(set < *first && first < second) {
        return None;
    }
    let speed = Q::ONE.plus(pace(other)?)?;
    speed.positive().then_some(())?;
    let fix = set_q.plus(first_q.minus(set_q)?.over(speed)?)?;
    let end = set_q.plus(second_q.minus(set_q)?.over(speed)?)?;
    let shown = fix.plus(end.minus(fix)?.times(Q::ONE.plus(pace(fixed)?)?)?)?;
    (end < Q::int(1440)?).then_some(())?;
    hhmm(shown.whole()?)
}

/// "It goes on keeping true time": a rate that has changed.
pub(super) fn odd(page: &Page) -> bool {
    page.lines.iter().any(|line| {
        // "Set to the local time", "the opposite day": not the true time.
        line.has_any(&["local", "opposite"]) ||
        // "Slow: it gains 10 minutes" says two different things.
        line.has("slow") && !line.has("fast") && line.has_any(&["gains", "gain", "gaining"]) && !line.has_any(&["loses", "lose", "losing"]) ||
        line.has("fast") && !line.has("slow") && line.has_any(&["loses", "lose", "losing"]) && !line.has_any(&["gains", "gain", "gaining"]) ||
        // "Both clocks gain time": told of one each, it cannot be so.
        line.has("both") && !line.asks && line.has_any(&["gain", "lose"]) && line.spans() == 0 ||
        // "The clock is an hour out".
        (0..line.toks.len()).any(|i| line.text(i) == "out" && i > 0 && matches!(line.toks.get(i - 1).map(|t| &t.kind), Some(Kind::Span(_)))) ||
        // "Corrected to the shown time".
        (0..line.toks.len()).any(|i| {
            line.text(i) == "to" && line.text(i + 1) == "the" && line.text(i + 3) == "time"
                && !matches!(line.text(i + 2), "correct" | "right" | "true" | "real" | "exact" | "actual" | "proper" | "same")
        }) ||
        (0..line.toks.len()).any(|i| {
            matches!(line.text(i), "keeps" | "keep" | "keeping" | "kept")
                && matches!(line.text(i + 1), "true" | "correct" | "right" | "perfect" | "good" | "exact" | "real")
        })
    })
}
