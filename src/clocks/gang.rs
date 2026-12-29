//! Second reader for a job shared by named people who start, stop and
//! come back at clock times.

use super::common::{Form, Q};
use super::flows::{assisted, lengths, same_time, someday, Part, Story, STEADY};
use super::lexicon::SAFE;
use super::plain::{proper_names, Leave, Page, Roster};
use super::read::{akin, risky, Kind};

pub(super) const ON: &[&str] = &[
    "start",
    "starts",
    "started",
    "begin",
    "begins",
    "began",
    "resume",
    "resumes",
    "resumed",
    "return",
    "returns",
    "returned",
    "rejoin",
    "rejoins",
    "rejoined",
    "restart",
    "restarts",
    "restarted",
    "back",
    "joins",
    "joined",
    "join",
    "arrives",
    "arrived",
    "begun",
    "commence",
    "commences",
    "commenced",
];
pub(super) const OFF: &[&str] = &[
    "leave",
    "leaves",
    "left",
    "stop",
    "stops",
    "stopped",
    "pause",
    "pauses",
    "paused",
    "quits",
    "away",
    "off",
    "break",
    "breaks",
    "rests",
    "departs",
    "departed",
    "absent",
    "interruption",
    "interruptions",
    "stopping",
    "pausing",
    "resting",
    "withdrawn",
    "withdraws",
    "withdrew",
    "suspended",
    "suspends",
    "halted",
    "halts",
    "reassigned",
    "released",
    "relieved",
    "excused",
];
pub(super) const GOES: &[&str] = &[
    "carry",
    "carries",
    "carried",
    "continue",
    "continues",
    "continued",
    "keep",
    "keeps",
    "kept",
    "work",
    "works",
    "working",
    "worked",
    "going",
];
pub(super) const DONE: &[&str] = &[
    "finished",
    "done",
    "complete",
    "completed",
    "finish",
    "finishes",
    "finishing",
    "completion",
];
/// What people stop for; harmless only after "for", "from" or "after".
const PAUSES: &[&str] = &[
    "lunch",
    "rest",
    "break",
    "tea",
    "coffee",
    "meal",
    "dinner",
    "supper",
    "breakfast",
    "snack",
    "pause",
    "breather",
    "prayers",
    "meeting",
    "call",
];
pub(super) const WORDS: &[&str] = &[
    "alone",
    "single-handed",
    "job",
    "task",
    "pace",
    "paces",
    "speed",
    "speeds",
    "rates",
    "whenever",
    "share",
    "shared",
    "team",
    "crew",
    "group",
    "trio",
    "pair",
    "side",
    "help",
    "helping",
    "on",
    "is",
    "anyone",
    "does",
    "do",
    "their",
    "finish",
    "finishes",
    "paces",
    "efforts",
    "effort",
    "labour",
    "labor",
    "hand",
    "hands",
    "solo",
    "unaided",
    "had",
    "took",
    "forgot",
    "noticed",
    "remembered",
    "saw",
    "timed",
    "checked",
    "finally",
    "went",
    "put",
    "fully",
    "completely",
    "entirely",
    "tools",
    "part",
    "permanently",
    "picked",
    "eat",
    "downed",
    "ready",
    "knocks",
    "knocked",
    "packs",
    "packed",
    "signs",
    "signed",
    "clocks",
    "clocked",
    "drops",
    "dropped",
    "heads",
    "headed",
    "steps",
    "stepped",
    "ducks",
    "ducked",
    "slips",
    "slipped",
    "walks",
    "walked",
    "nips",
    "nipped",
    "wanders",
    "wandered",
    "pulled",
    "summoned",
    "called",
    "sent",
    "onto",
    "another",
    "project",
    "planned",
    "broke",
    "goes",
    "comes",
    "empty",
    "clean",
    "clear",
    "tidy",
    "completes",
    "complete",
];

/// What the teller of the story is called when he or she is one of the crew.
const TELLER: &str = "myself";

/// "I could do it in 6 hours, Ana in 9": the teller works too, so "I" and
/// "me" become a name in the sentences that tell of the work.
fn voiced(page: &mut Page) {
    let is_i = |w: &str| matches!(w, "i" | "me" | "i'd" | "i'll" | "i'm" | "i've");
    let rated = |l: &&super::read::Line| {
        l.spans() > 0
            && l.toks
                .iter()
                .any(|t| is_i(&t.text) || t.text == "my" || t.text == "myself")
    };
    let paired = |l: &super::read::Line| {
        (0..l.toks.len()).any(|i| {
            let able = matches!(
                l.text(i + 1),
                "could" | "can" | "would" | "will" | "alone" | "take" | "need" | "finish"
            );
            (l.text(i) == "i" && able) || matches!(l.text(i), "i'd" | "i'll")
        })
    };
    if !page.lines.iter().filter(rated).any(paired) {
        return;
    }
    for line in &mut page.lines {
        if line.spans() + line.clocks() == 0 {
            continue;
        }
        for tok in line
            .toks
            .iter_mut()
            .filter(|t| is_i(&t.text) || t.text == "myself")
        {
            (tok.text, tok.cap) = (TELLER.to_string(), true);
        }
    }
}

/// "Knocked off", "gets back", "is called away": leaving or coming back
/// told by a common verb and a small word after it.
fn phrased(words: &[&str]) -> Option<(Part, usize)> {
    let [verb, next, third, ..] = words else {
        return None;
    };
    let off = match *verb {
        "knocks" | "knocked" | "packs" | "packed" | "signs" | "signed" | "clocks" | "clocked"
        | "drops" | "dropped" | "heads" | "headed" | "steps" | "stepped" | "goes" | "went"
        | "ducks" | "ducked" | "slips" | "slipped" | "walks" | "walked" | "nips" | "nipped"
        | "wanders" | "wandered" => {
            matches!(*next, "off" | "away" | "home" | "out")
                || (*next == "up" && verb.starts_with("pack"))
        }
        "gets" | "got" | "is" => {
            matches!(*next, "pulled" | "called" | "sent" | "summoned")
                && matches!(*third, "away" | "off" | "out" | "home" | "elsewhere")
        }
        "called" | "sent" | "pulled" => matches!(*next, "away" | "off" | "home" | "elsewhere"),
        "breaks" | "broke" => *next == "off",
        _ => false,
    };
    // "Went in for breakfast".
    if *verb == "goes"
        && matches!(*next, "in" | "inside" | "indoors")
        && matches!(*third, "for" | "at")
    {
        return Some((Part::Pol(false), 2));
    }
    // "Gets pulled onto another job".
    if matches!(
        *verb,
        "pulled" | "called" | "sent" | "moved" | "switched" | "moves" | "switches"
    ) && matches!(*next, "onto" | "to" | "on")
        && matches!(*third, "another" | "other" | "different")
    {
        return Some((Part::Pol(false), 3));
    }
    if off {
        return Some((
            Part::Pol(false),
            2 + usize::from(matches!(*verb, "gets" | "got" | "is")),
        ));
    }
    // "Picks up her brush again", "lays down his pen".
    let tool = words.iter().take(5).position(|w| *w == "again");
    if matches!(*verb, "picks" | "picked" | "takes" | "took") && *next == "up" {
        if let Some(k) = tool.filter(|k| *k >= 2) {
            return Some((Part::Pol(true), k + 1));
        }
    }
    let on = match *verb {
        "gets" | "got" | "goes" => *next == "back",
        "clocks" | "clocked" | "signs" | "signed" => *next == "on" || *next == "in",
        "sets" | "set" | "falls" => *next == "to" && *third == "work",
        "sits" if *next == "down" => {
            return Some((Part::Pol(true), 2 + usize::from(*third == "to")))
        }
        // "Came out to help".
        "comes" if *next == "back" => return Some((Part::Pol(true), 2)),
        "comes" => matches!(*next, "out" | "over" | "along" | "down" | "in") && *third == "to",
        _ => false,
    };
    on.then_some((
        Part::Pol(true),
        2 + usize::from(*third == "work" || *third == "to"),
    ))
}

pub(super) fn gang(page: &mut Page) -> Option<String> {
    if page.form != Form::Clock || !page.lines.iter().any(|l| l.spans() > 0) {
        return None;
    }
    someday(page);
    page.someday();
    page.phrases(STEADY);
    voiced(page);
    let mut names = proper_names(&page.lines);
    // "Brother Anselm", later "Anselm" alone: one person.
    let longer = names.clone();
    names.retain(|name| {
        longer
            .iter()
            .filter(|full| full.len() > name.len() && full.ends_with(name))
            .count()
            != 1
    });
    if page
        .lines
        .iter()
        .any(|l| l.toks.iter().any(|t| t.text == TELLER))
    {
        names.push(vec![TELLER.to_string()]);
    }
    // A name that only ever opens sentences: "Gus starts ...", "Gus is away ...".
    for line in &page.lines {
        let Some(tok) = line
            .toks
            .first()
            .filter(|t| t.cap && t.word() && t.text.len() > 1)
        else {
            continue;
        };
        let text = tok.text.as_str();
        let common = SAFE.contains(&text)
            || WORDS.contains(&text)
            || ON.contains(&text)
            || GOES.contains(&text);
        let opens = |other: &&super::read::Line| other.toks.first().is_some_and(|t| t.text == text);
        let name = vec![tok.text.clone()];
        if !common
            && !risky(text)
            && page.lines.iter().filter(opens).count() >= 2
            && !names.iter().any(|n| n.contains(&tok.text))
        {
            names.push(name);
        }
    }
    let roster = Roster { names };
    if !(2..=8).contains(&roster.names.len()) {
        return None;
    }
    // Each person's time for the whole job: a name with a length, in turn.
    let mut rates: Vec<Option<Q>> = vec![None; roster.names.len()];
    let mut job: Vec<String> = Vec::new();
    let known = |w: &str| {
        let verb = ON.contains(&w) || OFF.contains(&w) || GOES.contains(&w) || DONE.contains(&w);
        SAFE.contains(&w) || WORDS.contains(&w) || verb
    };
    let mut begun = false;
    for l in 0..page.lines.len() {
        let line = page.lines.get(l)?;
        if lengths(page, l) == 0 {
            // Scene-setting sentences name the job too.
            if !begun {
                let plain = |t: &&super::read::Tok| {
                    t.word() && !t.cap && !known(&t.text) && !risky(&t.text)
                };
                job.extend(line.toks.iter().filter(plain).map(|t| t.text.clone()));
            }
            begun |= line.clocks() > 0;
            continue;
        }
        if line.clocks() > 0 {
            return None;
        }
        let mut people: Vec<usize> = Vec::new();
        let mut lengths: Vec<Q> = Vec::new();
        let mut order = String::new();
        let mut marks: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < line.toks.len() {
            let tok = line.toks.get(i)?;
            if tok.text == "one day" && i == 0 {
                return None;
            } else if let Kind::Span(length) = tok.kind {
                lengths.push(length);
                order.push('s');
                marks.push((i, 1));
            } else if let Some((found, len)) = roster.mention(line, i).filter(|_| tok.cap) {
                let [one] = found.as_slice() else {
                    return None;
                };
                people.push(*one);
                order.push('n');
                marks.push((i, len));
                i += len;
                continue;
            } else if tok.word() && !known(&tok.text) && !risky(&tok.text) {
                job.push(tok.text.clone());
            }
            i += 1;
        }
        let k = people.len();
        let paired = order == "ns".repeat(k);
        let listed =
            order == format!("{}{}", "n".repeat(k), "s".repeat(k)) && line.has("respectively");
        // "9 hours for Ahmed alone, 8 hours for Birgit alone".
        let given = order == "sn".repeat(k)
            && marks.iter().all(|(i, _)| {
                let name = !matches!(line.toks.get(*i).map(|t| &t.kind), Some(Kind::Span(_)));
                !name || matches!(line.before(*i), "for" | "by" | "with")
            });
        if k == 0 || !(paired || listed || given) {
            return None;
        }
        for (person, length) in people.iter().zip(&lengths) {
            let rate = Q::ONE.over(*length).filter(|r| r.positive())?;
            if rates.get_mut(*person)?.replace(rate).is_some() {
                return None;
            }
        }
        for (i, len) in marks {
            page.mark(l, i, len);
        }
    }
    let rates: Vec<Q> = rates.into_iter().collect::<Option<_>>()?;
    page.purposes(&[WORDS, ON, OFF, GOES, DONE].concat());
    // What people stop for is harmless after "for", "from" or "after".
    for l in 0..page.lines.len() {
        for i in 0..page.lines.get(l)?.toks.len() {
            if !matches!(page.text(l, i), "for" | "from" | "after") {
                continue;
            }
            let article = matches!(
                page.text(l, i + 1),
                "a" | "an" | "his" | "her" | "their" | "the" | "some"
            );
            let at = i + 1 + usize::from(article);
            if PAUSES.contains(&page.text(l, at)) {
                page.mark(l, i, at + 1 - i);
            }
        }
        // "Break for a meeting", "stopped for prayers": the reason, not a length.
        for i in 0..page.lines.get(l)?.toks.len() {
            let left = (1..=2).any(|b| i >= b && OFF.contains(&page.text(l, i - b)));
            let article = matches!(
                page.text(l, i + 1),
                "a" | "an" | "his" | "her" | "their" | "the" | "some"
            );
            let mut at = i + 1 + usize::from(article);
            // "For a safety briefing", "for a cup of tea".
            while at < i + 5
                && page
                    .tok(l, at)
                    .is_some_and(|t| t.word() && !t.stop && !t.cap && !risky(&t.text))
                && page.tok(l, at + 1).is_some_and(|t| {
                    t.word()
                        && !super::lexicon::BONDS.contains(&t.text.as_str())
                        && !matches!(t.text.as_str(), "at" | "from" | "until")
                })
            {
                at += 1;
            }
            let reason = page.tok(l, at).is_some_and(|t| {
                t.word()
                    && !t.cap
                    && !risky(&t.text)
                    && !matches!(t.text.as_str(), "good" | "day" | "rest" | "ever" | "whole")
            });
            let ended = page.tok(l, at).is_some_and(|t| t.stop)
                || matches!(
                    page.text(l, at + 1),
                    "at" | "and" | "but" | "from" | "until" | ""
                );
            if page.text(l, i) == "for" && left && reason && ended && !page.marked(l, at) {
                page.mark(l, i, at + 1 - i);
            }
        }
        // "Stop to eat": why they stop changes nothing.
        for i in 0..page.lines.get(l)?.toks.len() {
            let why = matches!(
                page.text(l, i + 1),
                "eat" | "rest" | "drink" | "sleep" | "nap"
            );
            if page.text(l, i) == "to" && why && OFF.contains(&page.text(l, i.wrapping_sub(1))) {
                page.mark(l, i, 2);
            }
        }
    }
    page.phrases(&[
        "more than one of them",
        "more than one",
        "after that",
        "after this",
        "after which",
        "from then on",
        "from that moment on",
        "from that point on",
        "on her own",
        "on his own",
        "on their own",
        "by herself",
        "by himself",
        "by themselves",
        "at once",
        "side by side",
        "different parts",
        "no other breaks are planned",
        "no other breaks are taken",
        "no other interruptions are planned",
        "no other interruptions are taken",
        "no further breaks are planned",
        "no further breaks are taken",
        "no further interruptions are planned",
        "no further interruptions are taken",
        "no other interruptions",
        "no other breaks",
        "no other pauses",
        "no further interruptions",
        "no further breaks",
        "is not replaced",
        "will not be replaced",
        "without a break",
        "without a pause",
        "without stopping",
        "without any breaks",
        "none of them ever sped up or slowed down",
        "one morning",
        "we had a",
        "their speeds",
        "their rates",
        "their paces",
    ]);
    let finished = |page: &Page, l: usize, i: usize| {
        let text = page.text(l, i);
        let made = text.ends_with("ed") || text.ends_with("wn") || text.ends_with("en");
        // "Until the hall is clean": the state the job leaves behind.
        let being = page
            .lines
            .get(l)
            .is_some_and(|x| x.has_any(&["is", "are", "was", "were", "be"]));
        let state = being
            && page
                .tok(l, i)
                .is_some_and(|t| t.stop || page.tok(l, i + 1).is_none());
        let kin = job.iter().any(|w| akin(w, text));
        // "Until the barn is empty ... When is the barn empty?"
        let asked = !SAFE.contains(&text)
            && !ON.contains(&text)
            && !OFF.contains(&text)
            && page.lines.iter().any(|x| {
                x.asks
                    && (1..x.toks.len())
                        .any(|k| x.text(k) == text && x.toks.iter().any(|t| t.text == "is"))
            });
        DONE.contains(&text) || (made && kin) || (state && (kin || asked || text == "ready"))
    };
    let label = |page: &Page, l: usize, i: usize| -> Option<(Part, usize)> {
        let line = page.lines.get(l)?;
        let tok = page.tok(l, i)?;
        if page.marked(l, i) {
            return None;
        }
        if tok.cap {
            if let Some((found, len)) = roster.mention(line, i) {
                return Some(match found.as_slice() {
                    [_] => (Part::Who(found), len),
                    _ => (Part::Vague, len),
                });
            }
        }
        // "Their rates add when they work at the same time" tells no event.
        if let Some(found) = same_time(page, l, i).filter(|_| {
            line.clocks() > 0 || !line.has_any(&["add", "adds", "added", "rates", "rate"])
        }) {
            if !line.asks {
                return Some(found);
            }
        }
        let count = |k: usize| match page.tok(l, k).map(|t| &t.kind) {
            Some(Kind::Num(q)) => q.whole().and_then(|n| usize::try_from(n).ok()),
            _ => None,
        };
        let text = tok.text.as_str();
        let words: Vec<&str> = (0..6).map(|k| page.text(l, i + k)).collect();
        let timed = matches!(page.tok(l, i + 1).map(|t| &t.kind), Some(Kind::Clock(_)));
        if let Some(found) = phrased(&words) {
            return Some(found);
        }
        let part = match words.as_slice() {
            ["for", "good", ..] => (Part::Gone, 2),
            ["for", "the", "day", ..] => (Part::Gone, 3),
            ["for", "the", "rest", "of", "the", "day"] => (Part::Gone, 6),
            ["permanently", ..] => (Part::Gone, 1),
            ["all", _, ..] if count(i + 1).is_some() => (Part::Open(count(i + 1)), 2),
            ["all", "of", "them", ..] => (Part::Open(None), 3),
            ["the", "other", _, ..] if count(i + 2).is_some() => (Part::Others(count(i + 2)), 3),
            ["the", "others", ..] => (Part::Others(None), 2),
            ["the", "other", "one", ..] => (Part::Others(Some(1)), 3),
            ["everyone" | "everybody", "else", ..] => (Part::Others(None), 2),
            ["the", _, ..] if count(i + 1).is_some() => (Part::Open(count(i + 1)), 2),
            ["everyone" | "everybody", ..] => (Part::Open(None), 1),
            ["both", "of", "them", ..] => (Part::Open(Some(2)), 3),
            ["both", ..] => (Part::Open(Some(2)), 1),
            ["they" | "them" | "we" | "us", ..] => (Part::They, 1),
            ["had" | "has" | "have", "to", "go" | "leave", ..] => (Part::Pol(false), 3),
            ["picked" | "picks" | "pick", "up", "again", ..] => (Part::Pol(true), 3),
            ["got" | "gets" | "get", "going" | "started" | "cracking", ..] => (Part::Pol(true), 2),
            ["downed" | "downs" | "down", "tools", ..] => (Part::Pol(false), 2),
            ["stays" | "stay" | "stayed", "away", ..] => (Part::Gone, 2),
            ["take" | "takes" | "took" | "have" | "has", "a" | "an" | "his" | "her" | "their", rest, ..]
                if PAUSES.contains(rest) =>
            {
                (Part::Pol(false), 3)
            }
            ["takes" | "take" | "took", "no", "further" | "more" | "other", "part", ..] => {
                (Part::Gone, 4)
            }
            ["no", "more" | "further", ..] => (Part::Neg, 2),
            ["otherwise", ..] => (Part::Other, 1),
            ["go" | "goes" | "went" | "heads" | "sent", "home", ..] => (Part::Pol(false), 2),
            ["until" | "till", ..] if timed => return None,
            ["until" | "till", ..] => (Part::Until, 1),
            ["throughout", ..] => (Part::Ever, 1),
            ["before", ..] if (0..line.toks.len()).any(|k| finished(page, l, k)) => {
                (Part::Until, 1)
            }
            ["not" | "never" | "no" | "neither" | "without" | "nobody" | "none", ..] => {
                (Part::Neg, 1)
            }
            _ if text.ends_with("n't") => (Part::Neg, 1),
            _ if finished(page, l, i) => (Part::Done, 1),
            _ if ON.contains(&text) => (Part::Pol(true), 1),
            _ if OFF.contains(&text) => (Part::Pol(false), 1),
            _ if GOES.contains(&text) => (Part::Goes, 1),
            _ => return None,
        };
        Some(part)
    };
    let mut story = Story {
        crew: true,
        ..Story::default()
    };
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
    // One question: when the job is done, said outright or as "that".
    let [q] = questions.as_slice() else {
        return None;
    };
    let line = page.lines.get(*q)?;
    let when = line.has("when") || line.has_any(&["time", "moment"]);
    let outright = (0..line.toks.len()).any(|k| finished(page, *q, k));
    let pointed =
        line.has_any(&["that", "then", "this"]) && story.ends.contains(&q.wrapping_sub(1));
    let acts = (0..line.toks.len())
        .any(|k| matches!(label(page, *q, k), Some((Part::Pol(_) | Part::Who(_), _))));
    if !when || !(outright || pointed) || acts {
        return None;
    }
    // "When is the last board painted?": the end of the whole job.
    if outright {
        for k in 1..page.lines.get(*q)?.toks.len() {
            if page.text(*q, k) == "last" && page.text(*q, k - 1) == "the" {
                page.mark(*q, k, 1);
            }
        }
    }
    let all = i128::try_from(rates.len()).ok()?;
    // "Whenever two or three of them paint together": any part of the crew.
    page.counts(&(2..=all).collect::<Vec<i128>>());
    let leave = Leave {
        words: &[WORDS, ON, OFF, GOES, DONE].concat(),
        strangers: false,
        kin: &job,
        echo: false,
        strict: true,
        early: &[],
    };
    page.settled(&leave).then_some(())?;
    story.play(&rates)
}

/// Rates told of a person with help, or of several jobs.
pub(super) fn odd(page: &Page) -> bool {
    let turned = |l: &super::read::Line| {
        l.asks && l.spans() == 0 && l.has_any(&["with", "alone", "herself", "himself"])
    };
    // "Paints without a break but with one hand".
    let handed = |l: &super::read::Line| {
        (0..l.toks.len()).any(|i| {
            l.text(i) == "with"
                && (1..=3).any(|k| matches!(l.text(i + k), "hand" | "hands" | "arm" | "eye"))
        })
    };
    page.lines.iter().any(handed)
        || assisted(page, &[WORDS, GOES].concat())
        || page.lines.iter().any(turned)
}
