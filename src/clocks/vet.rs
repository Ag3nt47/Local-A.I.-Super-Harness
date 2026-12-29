//! The last check before an answer leaves: a word no list knows must stand
//! where only a thing's name can. An unknown deed ("is plugged at 16:00") or
//! an unknown qualifier beside a number could change the story, so either
//! one means no answer.

use super::lexicon::{BONDS, DEEDS, KNOWN, OPENERS, SAFE, TALK};
use super::plain::{few, singular, Page};
use super::read::{akin, risky, Kind, Line, Tok};

/// The words a family knows besides those every family does.
pub(super) struct Speech {
    pub(super) words: &'static [&'static [&'static str]],
    /// The family tells of a job in verbs of its own ("tiling", "to tile").
    pub(super) job: bool,
    /// The family tells of no event that a "not" could deny: trains leave,
    /// clocks gain, offices close.
    pub(super) still: bool,
    /// The things of the family that a sentence without figures may be about.
    pub(super) said: super::whole::Said,
    /// Wordings of known words that this family must not answer.
    pub(super) odd: fn(&Page) -> bool,
}

/// Before a time or a length these say it is not the exact one.
fn blurred(line: &Line, at: usize) -> bool {
    let lead = line.before(at);
    let loose = [
        "past", "over", "under", "above", "below", "beyond", "near", "towards", "toward",
    ];
    loose.contains(&lead) || (lead == "to" && at > 1 && line.text(at - 2) == "up")
}

/// The stretch around a token, up to the nearest joining words.
fn stretch(line: &Line, at: usize) -> std::ops::Range<usize> {
    let edge = |i: usize| {
        line.toks
            .get(i)
            .is_none_or(|t| BONDS.contains(&t.text.as_str()))
    };
    let from = (0..at).rev().find(|i| edge(*i)).map_or(0, |i| i + 1);
    let to = (at..=line.toks.len()).find(|i| edge(*i)).unwrap_or(at);
    from..to
}

/// The words of the stretch around a token.
pub(super) fn around(line: &Line, at: usize) -> Vec<&str> {
    stretch(line, at).map(|i| line.text(i)).collect()
}

/// Known words put together so that a time or an event is no longer certain.
fn uncertain(line: &Line) -> bool {
    (0..line.toks.len()).any(|i| {
        let text = line.text(i);
        let value = |t: &Tok| matches!(t.kind, Kind::Clock(_) | Kind::Span(_) | Kind::Iso(_));
        let clocked = |t: &Tok| matches!(t.kind, Kind::Clock(_) | Kind::Day(_) | Kind::Iso(_));
        let after = line.text(i + 1);
        // "Well before its departure", "shortly after 08:00".
        let shifted = matches!(
            text,
            "well" | "long" | "shortly" | "just" | "right" | "soon" | "strictly" | "a while"
        ) && matches!(after, "before" | "after");
        // "The eve of the third Sunday", "by the 12th working day".
        let ranked =
            matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Ord(_))) || text == "last";
        let numbered = ranked
            && (matches!(line.toks.get(i + 1).map(|t| &t.kind), Some(Kind::Day(_)))
                || matches!(after, "working" | "business" | "open"));
        let the = i.saturating_sub(usize::from(line.before(i) == "the"));
        let beside = numbered
            && matches!(
                line.before(the),
                "of" | "near" | "by" | "from" | "in" | "until" | "towards" | "toward"
            );
        // "Cy may leave at 10:00", "she wants to start at 09:00".
        let beside_time = || {
            stretch(line, i)
                .filter_map(|k| line.toks.get(k))
                .any(clocked)
        };
        let unsure = line.toks.get(i).is_some_and(Tok::word)
            && !line.asks
            && (text == "should"
                || matches!(text, "may" | "could" | "want" | "wants") && beside_time());
        // "Were once 5 hours ahead".
        let bygone = text == "once"
            && matches!(line.before(i), "is" | "are" | "been")
            && line.toks.get(i + 1).is_some_and(value);
        // "Someone forgets to open it at 08:30": the deed may not be done.
        let meaning = [
            "forget",
            "forgets",
            "forgot",
            "forgotten",
            "try",
            "tries",
            "tried",
            "plan",
            "plans",
            "planned",
            "mean",
            "means",
            "meant",
            "intend",
            "intends",
            "intended",
            "hope",
            "hopes",
            "hoped",
            "pretend",
            "pretends",
            "pretended",
            "refuse",
            "refuses",
            "refused",
            "offer",
            "offers",
            "offered",
            "ask",
            "asks",
            "asked",
            "told",
            "promise",
            "promises",
            "promised",
            "agree",
            "agrees",
            "agreed",
            "decide",
            "decides",
            "decided",
            "threaten",
            "threatens",
            "expect",
            "expects",
            "omits",
            "omitted",
            "about",
            "likes",
            "liked",
            "said",
            "needs",
            "need",
            "needed",
            "reported",
            "believed",
            "thought",
            "claimed",
            "alleged",
            "rumoured",
            "ought",
            "likely",
            "unlikely",
            "allowed",
            "permitted",
            "trying",
            "hoping",
            "wishes",
            "wished",
            "able",
            "reckoned",
            "requested",
            "wanted",
            "urged",
            "reminds",
            "reminded",
            "bound",
            "prefers",
            "preferred",
            "supposed",
            "due",
        ];
        let meant = !line.asks
            && beside_time()
            && (after == "to" && meaning.contains(&text)
                || matches!(text, "set" | "is" | "are")
                    && after == "to"
                    && line.text(i + 2) == "be"
                    && line.toks.get(i + 3).is_some_and(|t| t.text.ends_with("ed"))
                    && text == "set");
        shifted
            || meant
            || bygone
            || beside
            || unsure
            || text == "might"
            || line.toks.get(i).is_some_and(value) && blurred(line, i)
    })
}

/// What a story may say of its rates.
pub(super) const CALM: &[&str] = &[
    "constant",
    "steady",
    "even",
    "fixed",
    "uniform",
    "unchanging",
    "unchanged",
    "unaffected",
    "regular",
    "same",
    "additive",
    "added",
    "add",
    "adds",
    "adding",
    "sum",
    "summed",
    "combine",
    "combines",
    "combined",
    "independent",
    "equal",
    "cumulative",
    "stable",
    "perfectly",
    "completely",
    "absolutely",
    "strictly",
    "purely",
    "not",
    "never",
    "neither",
    "none",
    "all",
    "both",
    "each",
    "always",
    "simply",
    "just",
    "also",
    "the",
    "a",
    "an",
    "in",
    "at",
    "as",
    "to",
    "for",
    "so",
    "and",
    "given",
    "known",
    "told",
    "is",
    "are",
    "be",
    "been",
    "stay",
    "stays",
    "remain",
    "remains",
    "do",
    "does",
    "did",
    "will",
    "can",
    "may",
    "should",
    "assumed",
    "taken",
    "considered",
    "from",
    "of",
    "on",
    "when",
    "whenever",
    "while",
    "together",
    "up",
    "that",
    "which",
    "by",
    "they",
    "we",
    "you",
    "it",
    "with",
    "or",
    "but",
    "if",
    "then",
    "whatever",
    "no",
    "ever",
    "there",
    "throughout",
    "exactly",
    "were",
    "was",
    "has",
    "have",
    "must",
    "independently",
    "quoted",
    "listed",
    "stated",
    "measured",
    "described",
    "during",
    "only",
    "directly",
    "supposed",
    "working",
    "work",
    "accumulate",
    "accumulates",
    "addition",
    "subtraction",
    "subtract",
    "algebraically",
    "additively",
    "simple",
    "plain",
    "simultaneous",
    "simultaneously",
    "effects",
    "assume",
    "obvious",
    "way",
    "depend",
    "error",
    "differences",
    "whichever",
    "several",
    "net",
    "increases",
    "subtracted",
];

/// What a calendar may be called when it is the everyday one.
const CIVIL: &[&str] = &[
    "ordinary",
    "normal",
    "usual",
    "standard",
    "civil",
    "gregorian",
    "everyday",
    "modern",
    "common",
    "regular",
    "western",
    "the",
    "a",
    "our",
    "this",
    "your",
    "same",
    "my",
    "of",
    "on",
    "by",
    "in",
    "and",
    "or",
    "from",
    "real",
];

/// Known words in a place where only a few of them keep the story as it is.
fn misplaced(page: &Page, speech: &Speech) -> bool {
    page.lines.iter().any(|line| {
        (0..line.toks.len()).any(|i| {
            let text = line.text(i);
            let next = line
                .toks
                .get(i + 1)
                .filter(|t| t.word() && !line.toks.get(i).is_some_and(|t| t.stop));
            // "The rates are falling", "their speeds clash".
            let linked =
                matches!(line.text(i + 1), "is" | "are" | "stay" | "remain") && next.is_some();
            let told = line
                .toks
                .get(i + 1 + usize::from(linked))
                .filter(|t| t.word());
            let paced = matches!(
                text,
                "rates" | "speeds" | "paces" | "flows" | "rate" | "speed" | "pace"
            ) && (linked || text.ends_with('s'))
                && next.is_some()
                && !line.asks
                && told.is_some_and(|t| {
                    !CALM.contains(&t.text.as_str())
                        && !t.proper()
                        && !t.text.ends_with("n't")
                        && (linked || !t.text.ends_with("ing"))
                });
            // "Falling flow rates": they must stay as they are.
            let sliding = matches!(
                text,
                "falling"
                    | "rising"
                    | "dropping"
                    | "declining"
                    | "slowing"
                    | "growing"
                    | "shrinking"
            ) && line.has_any(&[
                "rate", "rates", "speed", "speeds", "pace", "paces", "flow", "flows",
            ]);
            // "The lunar calendar".
            let dated = text == "calendar"
                && !matches!(line.text(i + 1), "question" | "puzzle" | "problem")
                && line.toks.get(i).is_some_and(|t| !t.cap)
                && line
                    .toks
                    .get(i.wrapping_sub(1))
                    .is_some_and(|t| t.word() && !t.stop && !CIVIL.contains(&t.text.as_str()));
            // "10 hours by machine": not that person's own work.
            let hands = speech.job
                && text == "by"
                && line.spans() > 0
                && next.is_some_and(|t| {
                    !t.cap
                        && !SAFE.contains(&t.text.as_str())
                        && !OPENERS.contains(&t.text.as_str())
                        && !t.text.ends_with("self")
                        && !t.text.ends_with("selves")
                        && !t.text.ends_with("ing")
                });
            paced || dated || hands || sliding
        })
    })
}

/// What a story may say never happens: that something stops, turns back or
/// changes. "An express never leaves" is another story.
const NEVERS: &[&str] = &[
    "stop",
    "stops",
    "stopped",
    "stopping",
    "halt",
    "halts",
    "halted",
    "pause",
    "pauses",
    "paused",
    "rest",
    "rests",
    "rested",
    "break",
    "breaks",
    "change",
    "changes",
    "changed",
    "changing",
    "vary",
    "varies",
    "varied",
    "return",
    "returns",
    "returned",
    "come",
    "comes",
    "came",
    "goes",
    "went",
    "go",
    "again",
    "ever",
    "reset",
    "touched",
    "touches",
    "corrected",
    "adjusted",
    "adjusts",
    "corrects",
    "resets",
    "speeds",
    "slows",
    "speed",
    "slow",
    "left",
    "leaves",
    "to",
    "more",
    "back",
    "at",
    "on",
    "closed",
    "closes",
    "shut",
    "opened",
    "opens",
    "both",
    "moves",
    "gets",
    "takes",
    "took",
    "off",
    "turned",
    "switched",
    "interrupted",
    "set",
    "makes",
    "wavers",
    "alters",
    "differs",
    "stands",
];

/// A verb that carries the story of a page that has no events to deny.
const MOVING: &[&str] = &[
    "leave", "leaves", "depart", "departs", "run", "runs", "travel", "travels", "start", "starts",
    "gain", "gains", "lose", "loses", "fly", "flies", "operate", "operates", "sail", "sails",
    "land", "lands", "arrive", "arrives", "ahead", "behind", "held", "ready", "closed", "shut",
    "closes",
];

/// "Until the tank is almost full", "an express never leaves": the known
/// words around such a word no longer mean what the reader took from them.
fn denied(page: &Page, begun: usize, speech: &Speech) -> bool {
    page.lines.iter().skip(begun).any(|line| {
        (0..line.toks.len()).any(|i| {
            let text = line.text(i);
            let blurs = matches!(
                text,
                "almost"
                    | "nearly"
                    | "barely"
                    | "hardly"
                    | "rarely"
                    | "scarcely"
                    | "seldom"
                    | "practically"
                    | "virtually"
                    | "roughly"
                    | "approximately"
            );
            let not = text == "not" || text == "never" || text.ends_with("n't");
            let next = line.text(i + 1);
            let still = speech.still && !line.asks && not && MOVING.contains(&next);
            let wild = text == "never" && !NEVERS.contains(&next);
            blurs || still || wild
        })
    })
}

/// Openers that place a thing; the others only name it.
const PLACING: &[&str] = &[
    "of", "in", "at", "on", "by", "for", "from", "into", "onto", "with", "near", "through",
    "across", "along", "between", "via", "toward", "towards", "to",
];

/// After "a", these speak of some other thing of the same kind.
const LIKENED: &[&str] = &[
    "smaller",
    "larger",
    "bigger",
    "greater",
    "deeper",
    "wider",
    "taller",
    "simpler",
    "easier",
    "harder",
    "similar",
    "comparable",
    "neighbouring",
    "neighboring",
    "matching",
    "typical",
];

fn deed(word: &str) -> bool {
    DEEDS.contains(&word)
}

/// A token that carries a value: a time, a length, a weekday, a number.
fn datum(tok: &Tok) -> bool {
    !tok.word() && !matches!(tok.text.as_str(), "one" | "first")
}

/// Whether the stretch of a sentence around a token, up to the nearest
/// pause or joining word, has a verb that is known.
fn governed(line: &Line, at: usize) -> bool {
    let edge = |i: usize| {
        line.toks
            .get(i)
            .is_none_or(|t| BONDS.contains(&t.text.as_str()))
    };
    let mut from = at;
    while from > 0 && !edge(from - 1) && !line.toks.get(from - 1).is_some_and(|t| t.stop) {
        from -= 1;
    }
    let mut to = at;
    while !edge(to) && !line.toks.get(to).is_some_and(|t| t.stop) {
        to += 1;
    }
    (from..=to).any(|i| i != at && deed(line.text(i)) && line.before(i) != "to")
}

/// Words that the page shows to be names of things: "the ferry", "the left
/// tap would", "Trams from ...", "inlet P ... inlet Q", "cable car" twice.
fn nouns(page: &Page) -> Vec<String> {
    let mut found = Vec::new();
    let mut labelled: Vec<&str> = Vec::new();
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for line in &page.lines {
        for (i, tok) in line.toks.iter().enumerate() {
            let text = tok.text.as_str();
            let formed = text.ends_with("ed") || text.ends_with("ing") || text.ends_with("ly");
            if !tok.word()
                || formed
                || deed(text)
                || BONDS.contains(&text)
                || OPENERS.contains(&text)
            {
                continue;
            }
            let next = line.toks.get(i + 1).filter(|_| !tok.stop);
            let acts = next.is_some_and(|t| {
                deed(&t.text) || matches!(t.text.as_str(), "that" | "which" | "alone")
            });
            let subject = acts
                || next.is_none_or(|t| {
                    BONDS.contains(&t.text.as_str()) || PLACING.contains(&t.text.as_str())
                });
            let several = |k: usize| {
                matches!(line.toks.get(k).map(|t| &t.kind), Some(Kind::Num(_)))
                    && text.ends_with('s')
            };
            let article = |k: usize| {
                matches!(
                    line.text(k),
                    "a" | "an" | "the" | "neither" | "any" | "both"
                ) || several(k)
            };
            let near = i > 0 && article(i - 1) && !line.toks.get(i - 1).is_some_and(|t| t.stop);
            let far = i > 1
                && article(i - 2)
                && !deed(line.text(i - 1))
                && line.toks.get(i - 1).is_some_and(|t| t.word() && !t.stop);
            let opening = i == 0 && tok.cap && text.ends_with('s');
            if (subject && (near || opening)) || (acts && far) {
                found.push(singular(text));
            }
            let Some(next) = next else {
                continue;
            };
            let coded = next.text.len() == 1 || next.text.bytes().any(|b| b.is_ascii_digit());
            if (next.word() && next.cap && next.text.len() <= 3 && coded)
                || matches!(next.kind, Kind::Num(_))
            {
                // "Outlet R empties ...": a verb has its place after the label.
                let heads = (i == 0 || line.toks.get(i - 1).is_some_and(|t| t.stop))
                    && deed(line.text(i + 2));
                if (heads || labelled.contains(&text)) && !text.ends_with('s') {
                    found.push(text.to_string());
                }
                labelled.push(text);
            } else if next.word()
                && !deed(&next.text)
                && !PLACING.contains(&next.text.as_str())
                && !BONDS.contains(&next.text.as_str())
            {
                let pair = (text, next.text.as_str());
                if pairs.contains(&pair) && !OPENERS.contains(&pair.1) && !next.text.ends_with("ed")
                {
                    found.extend([singular(text), singular(&next.text)]);
                }
                pairs.push(pair);
            }
        }
    }
    found
}

/// "The spring fair" in the question when the story told of a harvest fair.
fn renamed(page: &Page, known: impl Fn(&str) -> bool) -> bool {
    // The word that tells which thing of its kind is meant, if one does.
    let sort = |l: &Line, i: usize| {
        let lead = i
            .checked_sub(1)
            .and_then(|k| l.toks.get(k))
            .filter(|t| t.word() && !t.stop && !t.proper())?;
        let free = !known(&lead.text) && !lead.text.ends_with("ly") && !lead.text.ends_with("'s");
        free.then(|| lead.text.clone())
    };
    let told = |w: &str| {
        page.lines
            .iter()
            .filter(|l| !l.asks)
            .any(|l| l.toks.iter().any(|t| akin(&t.text, w)))
    };
    page.lines.iter().filter(|l| l.asks).any(|l| {
        (1..l.toks.len()).any(|i| {
            let thing = l.text(i);
            let new = sort(l, i).is_some_and(|s| !told(&s))
                && l.toks.get(i).is_some_and(Tok::word)
                && !known(thing);
            new && page
                .lines
                .iter()
                .filter(|x| !x.asks)
                .any(|x| (1..x.toks.len()).any(|k| x.text(k) == thing && sort(x, k).is_some()))
        })
    })
}

/// Whether every word of the page is known or can only be a name.
pub(super) fn vetted(page: &mut Page, speech: &Speech) -> bool {
    page.purposes(&speech.words.concat());
    let page = &*page;
    let known = |w: &str| {
        SAFE.contains(&w)
            || KNOWN.contains(&w)
            || TALK.contains(&w)
            || deed(w)
            || OPENERS.contains(&w)
            || BONDS.contains(&w)
            || risky(w)
            || speech.words.iter().any(|list| list.contains(&w))
    };
    let clocked = |l: &Line| l.toks.iter().any(|t| matches!(t.kind, Kind::Clock(_)));
    let named = |w: &str| {
        page.lines
            .iter()
            .any(|l| l.toks.iter().any(|t| t.proper() && t.text == w))
    };
    let begun = page
        .lines
        .iter()
        .position(|l| l.toks.iter().any(|t| datum(t) && !few(t)))
        .unwrap_or(0);
    let timed = page.lines.iter().position(clocked).unwrap_or(0);
    // The words of the job, from the sentences before the story starts.
    let job = |w: &str| {
        let telling = page
            .lines
            .iter()
            .take(timed)
            .chain(page.lines.iter().filter(|l| l.spans() > 0));
        // Said once, it may be how the work is done: "working drunk".
        speech.job
            && telling
                .flat_map(|l| &l.toks)
                .any(|t| t.word() && !known(&t.text) && akin(&t.text, w))
            && page
                .lines
                .iter()
                .flat_map(|l| &l.toks)
                .filter(|t| t.word() && akin(&t.text, w))
                .count()
                > 1
    };
    let nouns = nouns(page);
    // "A smaller hall", "a similar tank": not the one the question is about.
    let likened = |l: &Line| {
        (1..l.toks.len()).any(|i| matches!(l.before(i), "a" | "an") && LIKENED.contains(&l.text(i)))
    };
    // "At a lower speed", "to the legal time": which speed, which time?
    let coloured = |l: &Line| {
        (1..l.toks.len()).any(|i| {
            let paced = matches!(
                l.text(i),
                "speed" | "speeds" | "pace" | "paces" | "rate" | "rates"
            );
            let word =
                if l.before(i) == "other" && matches!(l.text(i.wrapping_sub(2)), "every" | "all") {
                    "all"
                } else {
                    l.before(i)
                };
            let bare = l
                .toks
                .get(i - 1)
                .is_some_and(|t| t.word() && !t.stop && !t.cap && t.text.len() > 1);
            let plain = SAFE.contains(&word)
                || deed(word)
                || OPENERS.contains(&word)
                || BONDS.contains(&word);
            let family = word != "old" && speech.words.iter().any(|list| list.contains(&word));
            let verb = matches!(l.text(i + 1), "up" | "down");
            (paced && !verb || l.text(i) == "time")
                && bare
                && !(plain || family || TALK.contains(&word))
        })
    };
    // Offices are the one family that says which days count.
    let counting = speech.said.nouns.contains(&"closures");
    if !super::whole::accounted(page, &speech.said, counting) {
        return false;
    }
    if page
        .lines
        .iter()
        .any(|l| likened(l) || coloured(l) || uncertain(l))
        || renamed(page, known)
        || misplaced(page, speech)
        || denied(page, begun, speech)
        || (speech.odd)(page)
    {
        return false;
    }
    // The same thing told twice: once more, or only said again?
    let same = |a: &Line, b: &Line| {
        a.toks.len() == b.toks.len() && a.toks.iter().zip(&b.toks).all(|(x, y)| x.text == y.text)
    };
    let told = |l: usize, line: &Line| {
        line.toks.iter().any(datum) && page.lines.iter().skip(l + 1).any(|b| same(line, b))
    };
    if page.lines.iter().enumerate().any(|(l, line)| told(l, line)) {
        return false;
    }
    // Words that change any story, even one a reader has already used.
    let turning = |t: &Tok| {
        t.word()
            && matches!(
                t.text.as_str(),
                "half"
                    | "halfway"
                    | "halves"
                    | "halved"
                    | "thirds"
                    | "quarters"
                    | "ignore"
                    | "disregard"
                    | "backwards"
                    | "half-full"
                    | "half-empty"
                    | "nearly"
                    | "almost"
                    | "save"
            )
    };
    // "In the opposite order", "only on paper", even if there is an order or
    // a paper in the story.
    let idiom = |l: &Line, i: usize| {
        let taken = matches!(
            (l.before(i), l.text(i), l.text(i + 1)),
            ("then", "back", "again")
                | ("a", "catch", _)
                | ("either", "way", _)
                | ("said", "and", "done")
                | ("every", "second" | "third", "time")
                | ("up", "to", "a")
                | ("short", "of", "a" | "the" | "one")
                | ("long", "way", _)
                | ("on", "and", "off")
                | ("off", "and", "on")
                | ("before" | "after", "the", "change")
                | ("it", "back", _)
                | ("the", "other", "day")
                | ("first" | "last" | "next", "time", _)
                | (_, "way", "round")
                | ("not", "on", "that" | "this")
        );
        taken
            || matches!(
                (l.before(i), l.text(i)),
                (
                    "opposite" | "reverse" | "wrong" | "other" | "different" | "random",
                    "order"
                ) | ("on", "paper")
                    | (
                        "good" | "bad" | "fine" | "normal" | "typical" | "average",
                        "day"
                    )
                    | ("best" | "worst" | "ideal" | "usual", "case")
                    | ("in", "theory" | "principle" | "name" | "part")
                    | ("by" | "to", "rights" | "half")
            )
    };
    if page
        .lines
        .iter()
        .any(|l| (0..l.toks.len()).any(|i| idiom(l, i)))
        || page.lines.iter().flat_map(|l| &l.toks).any(turning)
    {
        return false;
    }
    // "The 24-hour and local time": a way of writing, read as a length.
    let notated = |l: &Line| {
        (0..l.toks.len()).any(|i| {
            let journey = [
                "layover", "stop", "stopover", "wait", "flight", "crossing", "journey", "trip",
                "drive", "ride", "pause", "break", "delay",
            ];
            l.toks.get(i).is_some_and(|t| {
                matches!(t.kind, Kind::Span(_)) && matches!(t.text.as_str(), "24-hour" | "12-hour")
            }) && !journey.contains(&l.text(i + 1))
        })
    };
    if page.lines.iter().any(notated) {
        return false;
    }
    let undated = !page.lines.iter().any(clocked);
    for (l, line) in page.lines.iter().enumerate().filter(|(l, line)| {
        // "Two bricklayers build a wall": the job is named before anything
        // is told of it, and the sentence was looked at as a whole.
        let named = line.toks.iter().any(|t| t.proper() || few(t));
        let naming = speech.job && *l == 0 && begun > 0 && named;
        !naming && !super::whole::heading(line)
    }) {
        // Words that only a sentence without figures may use.
        let spoken = |w: &str| {
            !line.asks
                && !line.toks.iter().any(|t| datum(t) && !few(t))
                && (speech.said.nouns.contains(&w) || speech.said.deeds.contains(&w))
        };
        // Whether the token before belongs to a noun phrase, and opens it.
        let (mut phrase, mut opens) = (false, false);
        for (i, tok) in line.toks.iter().enumerate() {
            let text = tok.text.as_str();
            let before = i
                .checked_sub(1)
                .and_then(|k| line.toks.get(k))
                .filter(|t| !t.stop);
            let next = line.toks.get(i + 1).filter(|_| !tok.stop);
            if !tok.word() {
                (phrase, opens) = (matches!(tok.kind, Kind::Num(_) | Kind::Ord(_)), true);
                continue;
            }
            // "Joining", "sitting": a form of a deed that is known.
            let stem = text.strip_suffix("ing").filter(|s| s.len() > 2);
            let turned = stem.is_some_and(|s| {
                let once = s.get(..s.len() - 1).filter(|_| {
                    s.bytes()
                        .rev()
                        .take(2)
                        .collect::<Vec<u8>>()
                        .windows(2)
                        .any(|w| w.first() == w.last())
                });
                deed(s) || deed(&format!("{s}e")) || once.is_some_and(deed)
            });
            // A purpose or a reason, already found to tell nothing.
            if page.marked(l, i)
                || tok.proper()
                || known(text)
                || spoken(text)
                || turned
                || text.len() == 1
                || (tok.cap && named(text))
            {
                // "Inlet A": a label, not an article.
                let label = tok.cap && i > 0 && text == "a";
                let opener = !label && OPENERS.contains(&text) || text.ends_with("'s");
                // "It blorfs for 27 minutes": what follows a pronoun is a verb.
                let pronoun = matches!(
                    text,
                    "it" | "he" | "she" | "they" | "i" | "we" | "you" | "there" | "who" | "which"
                );
                phrase = opener
                    || (phrase && !pronoun && !deed(text) && !BONDS.contains(&text) && !tok.stop);
                opens = opener;
                continue;
            }
            let dated = matches!(line.toks.get(i + 2).map(|t| &t.kind), Some(Kind::Month(_)));
            let label = |t: &Tok| {
                !dated
                    && matches!(&t.kind, Kind::Num(q) if q.whole().is_some_and(|n| (1..=20).contains(&n)))
            };
            let beside = before
                .is_some_and(|t| datum(t) && !matches!(t.kind, Kind::Num(_) | Kind::Ord(_)))
                || next.is_some_and(|t| datum(t) && !label(t));
            // "Could tile a hall in 12 hours", "Tiling a hall takes ...": the job.
            let rating = speech.job && !clocked(line);
            let helped = matches!(line.before(i), "can" | "could" | "would" | "will" | "to")
                && !text.ends_with("ed");
            let opening = i == 0 && tok.cap;
            let formed = text.ends_with("ed") && !text.ends_with("eed") || text.ends_with("ing");
            // "The filing day", "the day of lodging", "the general meeting is":
            // a deed used as a name; so is "the family", which is no adverb.
            let named_by =
                before.is_some_and(|t| t.text == "of" || !PLACING.contains(&t.text.as_str()));
            // "They all agree to begin": after "all" and "both" only a plural names things.
            let opened = opens
                && !(matches!(line.before(i), "all" | "both" | "these" | "those")
                    && !text.ends_with('s'));
            let owned = phrase && opened && named_by;
            let gerund = text.ends_with("ing")
                && (owned
                    || line.before(i) == "for"
                    || (phrase && tok.stop)
                    || phrase && next.is_some_and(|t| deed(&t.text)));
            let formed = formed && !gerund;
            // "Is tested on the 15th working day": what is done then is free;
            // the question must ask for the same thing.
            // "Promises the suit on the 9th ...": the thing done may come between.
            let to = (i + 1..i + 6).take_while(|k| {
                !BONDS.contains(&line.text(*k)) && line.toks.get(*k).is_some_and(Tok::word)
            });
            let on = to.last().map_or(i + 1, |k| k + 1);
            let due = matches!(
                line.toks.get(on).map(|t| &t.kind),
                Some(Kind::Ord(_) | Kind::Num(_))
            ) && matches!(line.text(on + 1), "working" | "business" | "open");
            let passive = matches!(line.before(i), "is" | "are" | "be") && text.ends_with("ed");
            let handled = due
                && (passive
                    || matches!(line.before(i), "is" | "are" | "be")
                    || (text.ends_with('s') && line.before(i) != "is"));
            // "None of these rates ever varied".
            let steady = matches!(text, "varied" | "changed" | "change")
                && line.has_any(&[
                    "never", "none", "neither", "not", "didn't", "don't", "doesn't", "no",
                ]);
            let asked = line.asks
                && page.lines.iter().any(|l| {
                    !l.asks
                        && l.toks
                            .iter()
                            .any(|t| t.text == text || (text.len() > 3 && akin(&t.text, text)))
                });
            // "The bread is baked on the first Sunday": what the yearly day or
            // the nth working day is for, and what the question asks about.
            let topic = undated
                && !beside
                && !line.asks
                && (formed || matches!(line.before(i), "is" | "are" | "be"))
                && page
                    .lines
                    .iter()
                    .any(|l| l.asks && l.toks.iter().any(|t| akin(&t.text, text)));
            // "Could tile a hall sober in 12 hours", "clocks in Sennick rarely
            // run": after a thing's name a new word may be no part of it.
            let echoed = || {
                let twin = |t: &Tok| {
                    t.word() && (t.text == text || (text.len() > 3 && akin(&t.text, text)))
                };
                page.lines
                    .iter()
                    .flat_map(|x| &x.toks)
                    .filter(|t| twin(t))
                    .count()
                    > 1
            };
            let rated = speech.job
                && next.is_some_and(|t| t.text == "in")
                && matches!(line.toks.get(i + 2).map(|t| &t.kind), Some(Kind::Span(_)));
            let drunk = speech.job
                && (before.is_some_and(Tok::proper) && next.is_none() && line.spans() > 0
                    || line.before(i) == "working");
            let trailing = drunk && !line.asks
                || phrase
                    && !opens
                    && (rated
                        || (before.is_some_and(Tok::proper)
                            && next.is_some_and(|t| deed(&t.text))));
            if trailing && !(handled || nouns.contains(&singular(text)) || echoed()) {
                return false;
            }
            let fits = if handled
                || steady
                || topic
                || (asked && !beside)
                || nouns.contains(&singular(text))
            {
                true
            } else if beside
                || (text.ends_with("ly")
                    && !matches!(text, "supply" | "assembly" | "family")
                    && !(owned && before.is_some_and(Tok::word)))
            {
                false
            } else if job(text) || (rating && (helped || (opening && text.ends_with("ing")))) {
                true
            } else if opening {
                // "Lena flies ...", "Coaches from ...", "Timeline: ...", "Settlement date?".
                let short = line.toks.len() <= 3 && !line.toks.iter().any(datum);
                let paired = next.is_some_and(Tok::word) && deed(line.text(i + 2));
                let subject = paired
                    || next.is_some_and(|t| {
                        deed(&t.text) || t.text == "and" || t.text.ends_with("ing")
                    });
                let coded = next.is_some_and(|t| t.word() && t.cap && t.text.len() <= 2)
                    && deed(line.text(i + 2));
                !formed && (coded || tok.stop || text.ends_with('s') || short || subject)
            } else {
                !formed && phrase && (opened || governed(line, i))
            };
            if !fits {
                return false;
            }
            (phrase, opens) = (!tok.stop, false);
        }
    }
    true
}
