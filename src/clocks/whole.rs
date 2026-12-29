//! Every sentence must earn its place, wherever it stands. A sentence with a
//! figure is read by the tool, and a question is what the reply is for; any
//! other sentence must speak of something the problem is about, use only
//! words known in such a sentence, and hold no word that points at, counts or
//! undoes what was told before. "Leave out the smallest" speaks of nothing
//! the page has, so there is no answer. The same is asked of every clause
//! that is hung on a sentence: "..., or so they say".

use super::flows::STEADY;
use super::lexicon::{BONDS, DEEDS, KNOWN, OPENERS, SAFE, TALK};
use super::plain::{few, Page, ALTERING};
use super::read::{akin, risky, Kind, Line, Tok};
use super::vet::CALM;

/// A sentence that only announces or files the problem speaks of these.
const TITLES: &[&str] = &[
    "question",
    "puzzle",
    "problem",
    "homework",
    "sums",
    "corner",
    "round",
    "data",
    "events",
    "timeline",
    "schedule",
    "itinerary",
    "summary",
    "planning",
    "newsletter",
];

/// Doubtful words that such a sentence may hold: they place an event in a
/// story, or are looked at one by one below.
const PLACED: &[&str] = &[
    "after",
    "before",
    "until",
    "till",
    "about",
    "during",
    "had",
    "assume",
    "assuming",
    "new",
    "wait",
    "waits",
    "pause",
    "pauses",
    "minute",
    "am",
    "not",
    "no",
    "none",
    "neither",
    "never",
    "nobody",
    "nothing",
    "without",
    "second",
    "minimum",
    "provided",
    "if",
    "minus",
    "scheduled",
    "though",
    "within",
    "speeds",
];

/// What may be denied without changing the story: that something stops,
/// changes, is touched, or that a day counts.
const DENIED: &[&str] = &[
    "stop",
    "stops",
    "stopped",
    "pause",
    "break",
    "breaks",
    "interruption",
    "interruptions",
    "change",
    "changes",
    "changed",
    "vary",
    "varies",
    "varied",
    "touch",
    "touched",
    "adjusted",
    "correction",
    "closed",
    "turned",
    "shut",
    "off",
    "depend",
    "later",
    "earlier",
    "speeds",
    "part",
    "notice",
    "noticing",
    "switched",
    "return",
    "returns",
];

/// More ways of saying that nothing else happens, or where the data stands.
const SETTLED: &[&str] = &[
    "as it had before",
    "as it did before",
    "at all other times",
    "at every other time",
    "no further changes",
    "no other interruptions are planned",
    "no other interruptions",
    "as day zero",
    "not day one",
    "next week",
    "as one of the",
    "all times are on the same day",
    "you are given the following",
];

/// Words that tie a sentence together and tell nothing by themselves.
const PLAIN: &[&str] = &[
    "the",
    "a",
    "an",
    "of",
    "in",
    "into",
    "on",
    "at",
    "to",
    "and",
    "or",
    "is",
    "are",
    "be",
    "been",
    "has",
    "have",
    "had",
    "having",
    "do",
    "does",
    "did",
    "will",
    "would",
    "may",
    "can",
    "could",
    "must",
    "should",
    "both",
    "all",
    "each",
    "every",
    "they",
    "them",
    "it",
    "he",
    "she",
    "you",
    "we",
    "i",
    "us",
    "me",
    "his",
    "her",
    "their",
    "its",
    "this",
    "that",
    "these",
    "those",
    "which",
    "who",
    "whose",
    "with",
    "by",
    "for",
    "from",
    "when",
    "whenever",
    "while",
    "until",
    "till",
    "before",
    "after",
    "then",
    "there",
    "as",
    "so",
    "but",
    "between",
    "also",
    "just",
    "simply",
    "one's",
    "than",
    "if",
    "or",
    "nor",
    "not",
    "no",
    "none",
    "neither",
    "never",
    "nobody",
    "nothing",
    "without",
    "your",
    "my",
    "our",
    "i'm",
    "i've",
    "it's",
    "other",
    "another",
    "one",
    "two",
    "three",
    "four",
    "five",
    "same",
    "time",
    "moment",
    "instant",
    "whole",
    "own",
    "itself",
    "themselves",
    "himself",
    "herself",
    "yourself",
    "any",
    "anything",
    "something",
    "someone",
    "somebody",
    "people",
    "person",
    "first",
    "second",
    "third",
    "last",
    "more",
    "several",
    "during",
    "am",
    "through",
    "here",
    "being",
    "together",
    "again",
    "get",
    "gets",
    "got",
    "need",
    "needs",
    "how",
    "much",
];

/// Whether a sentence without figures is made only of words whose part in
/// such a sentence is known. Before the story starts it may also name new
/// things ("a stone water butt behind her cottage"); the last check sees to
/// it that those words stand where only names can.
fn spoken(page: &Page, l: usize, line: &Line, i: usize, said: &Said, opening: bool) -> bool {
    let (text, next) = (line.text(i), line.text(i + 1));
    let Some(tok) = line.toks.get(i) else {
        return true;
    };
    // "The red clock", "a cold tap": next to the thing it describes.
    let named = matches!(
        line.before(i),
        "a" | "an"
            | "the"
            | "my"
            | "his"
            | "her"
            | "our"
            | "their"
            | "your"
            | "two"
            | "three"
            | "old"
    ) || line.before(i).ends_with("'s");
    let attribute = general(text)
        && !DEEDS.contains(&text)
        && named
        && !next.is_empty()
        && !tok.stop
        && (next == "one" || !PLAIN.contains(&next));
    !tok.word()
        || PLAIN.contains(&text)
        || text.ends_with("n't")
        || (line.toks.len() < 3 && next == "date")
        || CALM.contains(&text)
        || said.nouns.contains(&text)
        || said.deeds.contains(&text)
        || attribute
        // "Until the last board is painted".
        || (line.before(i) == "last" && line.has("until"))
        || tok.proper()
        || echoed(page, l, tok)
        || (matches!(text, "answer" | "reply" | "respond") && line.before(i) == "and" && next.is_empty())
        // A new name, before the story starts; but "the line has a branch".
        || (opening
            && !(matches!(line.text(i.wrapping_sub(2)), "has" | "have" | "had") && line.before(i) != "been")
            && ![DEEDS, KNOWN, SAFE, BONDS].iter().any(|list| list.contains(&text)))
}

/// What the sentences of one family may be about, and what they may say.
pub(super) struct Said {
    pub(super) nouns: &'static [&'static str],
    pub(super) deeds: &'static [&'static str],
}

fn general(word: &str) -> bool {
    [SAFE, TALK, KNOWN, DEEDS, OPENERS, BONDS]
        .iter()
        .any(|list| list.contains(&word))
}

/// A figure that a tool must have read: a time, a length, a date, a speed.
fn figured(line: &Line) -> bool {
    line.toks.iter().enumerate().any(|(i, t)| {
        // "The 9th working day", "the 14th day on which it is open".
        let ranked = matches!(line.text(i + 1), "working" | "business")
            || (line.text(i + 1) == "day"
                && line.text(i + 2) == "on"
                && line.text(i + 3) == "which");
        match &t.kind {
            Kind::Word => false,
            Kind::Ord(_) => ranked && t.text != "first",
            Kind::Num(_) => ranked || (t.text.len() == 4 && t.text.starts_with(['1', '2'])),
            _ => true,
        }
    })
}

/// Sentence by sentence, whether the page holds nothing left unexplained.
pub(super) fn accounted(page: &Page, said: &Said, counting: bool) -> bool {
    let first = page.lines.iter().position(figured).unwrap_or(0);
    page.lines.iter().enumerate().all(|(l, line)| {
        !hung(page, l, line, said, l < first)
            && (line.asks || figured(line) || sound(page, l, line, said, counting, l < first))
    })
}

/// Whether a word names a thing that the page speaks of elsewhere too.
fn echoed(page: &Page, l: usize, tok: &Tok) -> bool {
    let text = tok.text.as_str();
    let named = tok.cap && text != "i" && (tok.proper() || text.len() == 1 || !general(text));
    let labelled = tok.cap && text.bytes().any(|b| b.is_ascii_digit());
    let thing = tok.word()
        && text.len() > 2
        && text != "short"
        && !ALTERING.contains(&text)
        && !general(text)
        && !risky(text);
    (named || thing || labelled)
        && page.lines.iter().enumerate().any(|(k, line)| {
            k != l
                && (figured(line) || line.asks)
                && line.toks.iter().any(|t| {
                    if text.len() < 3 || labelled {
                        t.cap && t.text == text
                    } else {
                        akin(&t.text, text)
                    }
                })
        })
}

/// Something that happens, or a state things are in, at no told time: the
/// story would have to say when.
fn unplaced(page: &Page, l: usize, line: &Line, denial: bool) -> bool {
    let carried = l
        .checked_sub(1)
        .is_some_and(|k| page.open.get(k) == Some(&true));
    let timed = line.has_any(&[
        "until",
        "till",
        "before",
        "throughout",
        "while",
        "when",
        "whenever",
        "moment",
        "minute",
        "time",
        "times",
        "remain",
        "remains",
        "stay",
        "stays",
        "stayed",
        "keep",
        "keeps",
        "kept",
        "left",
        "can",
        "through",
        "permanently",
        "running",
        "than",
    ]);
    let event = line.has_any(&[
        "opened", "closed", "open", "shut", "turned", "switched", "stopped", "stops", "stop",
        "emptied", "drained", "broken", "dry", "off", "break", "changed", "leaves", "leave",
        "start", "starts", "started", "full", "removed", "hole",
    ]);
    // "With a stop in Elmsford", "take off the drain", "emptied by a tap":
    // not things that happen in the story.
    let still = (0..line.toks.len()).any(|i| {
        matches!(
            (line.before(i), line.text(i)),
            ("a", "stop") | ("take" | "takes", "off")
        ) || (matches!(line.text(i), "emptied" | "drained")
            && matches!(line.text(i + 1), "by" | "through"))
            || (line.text(i) == "hole"
                && line.has_any(&["drain", "stopper", "plug", "tap", "taps", "hose", "hoses"]))
    });
    // "Open the whole time", "off for a while".
    let stretch = (0..line.toks.len()).any(|i| {
        (line.text(i) == "whole" && line.text(i + 1) == "time")
            || (line.text(i) == "a" && line.text(i + 1) == "while")
    });
    let timed = timed && (!stretch || line.has_any(&["until", "till"]));
    let event = event && !still;
    let there = denial && line.has_any(&["there", "here", "needed"])
        || (denial
            && line.toks.len() < 6
            && line.has_any(&["bus", "buses", "tram", "ferry", "boat"]));
    (event && !timed && !carried && !denial) || there
}

/// "The holidays do not count": only the day it all starts may be left out,
/// and only days with a figure may be closed.
fn uncounted(line: &Line) -> bool {
    let counts = line.has_any(&["count", "counts", "counted", "included", "counting"]);
    let start = line.has_any(&["day", "date"])
        && (line.has_any(&["of", "which", "when", "itself", "that", "it", "this"])
            || (1..line.toks.len()).any(|i| {
                line.text(i) == "day"
                    && !matches!(
                        line.before(i),
                        "the" | "a" | "one" | "each" | "every" | "last" | "next"
                    )
            }));
    let others = line.has_any(&[
        "after", "before", "holiday", "holidays", "weekend", "weekends", "closed", "last",
    ]);
    (counts && (!start || others))
        || line.has_any(&["closed", "shut", "closes"])
        || (counts && line.has("work"))
}

/// Where a new part of a sentence may begin.
const JOINTS: &[&str] = &[
    "but", "or", "and", "if", "then", "as", "though", "except", "unless", "while", "when", "which",
    "at", "in", "on", "for", "until", "after", "before", "so", "because", "instead", "with", "to",
    "by", "like", "plus", "minus", "barring", "where", "not", "more", "since",
];

/// Which words belong to a known way of saying that all stays the same:
/// "the rates never change", "shut at all other times".
fn calmed(line: &Line) -> Vec<bool> {
    let n = line.toks.len();
    let mut calm = vec![false; n];
    for words in STEADY.iter().chain(SETTLED) {
        let words: Vec<&str> = words.split(' ').collect();
        for i in 0..n {
            if words
                .iter()
                .enumerate()
                .all(|(k, w)| line.text(i + k) == *w)
            {
                calm.iter_mut()
                    .skip(i)
                    .take(words.len())
                    .for_each(|slot| *slot = true);
            }
        }
    }
    calm
}

/// Whether such a part is a known way of saying what is clear anyway.
fn idle(words: &str) -> bool {
    let shapes: [&crate::harness::pattern::Regex; 6] = [
        // What the figure before is a figure of.
        re!(
            r"^(and |if |while |to [a-z]+ the [a-z]+ )*(used |working |running |acting )*(alone|solo|unaided|unassisted|single-handed|individually|separately|(all )?(by (itself|himself|herself|myself|themselves)|on (its|his|her|my|their) own))$"
        ),
        re!(
            r"^(in|for|per|with|during) (each|every) ((true|real|correct|full|passing) )?hour( of (true|real) time)?( that (really )?passes)?$"
        ),
        re!(
            r"^(and )?(then )?(it )?(is )?(shut|closed|open|off|on|in|at) (at )?(all other times|every other time|the rest of the time)$|^(exactly )?(on|in|on then|as well|after (that|this|this time|then)|(on|later on)? ?(that|the same|the) (same )?day|later that day|(that|this|the same) (morning|afternoon|evening|night)|at (this|that|the same) (time|moment|instant)|as (it is|they are)|(on|in|open|off) (as well|too)|when|at the earliest|in use|for the run|in the air|then|from then on|to (the|its) (right|correct|true) time|(then )?runs (fast|slow))$"
        ),
        // Something that ends for good, or does not happen at all.
        re!(
            r"^(and )?(it |they |he |she )?(does|do|did|will|would) not (come back|resume|return|restart|stop)( again)?$|^(and )?will not be replaced$|^(and )?(takes|take|took) no (further )?part$|^for (good|the day|it|lunch|tea|supper|a (short )?(break|rest)|a [a-z]+ (briefing|meeting|break|rest))$|^and goes home$|^and never (returns|comes back)$|^if nothing (else )?is (running|coming in|open)$|^which$|^by mistake$|^and$|^at its (base|bottom|foot)$|^and this happens$|^when (both|all|they)( all| both)?( of them)? (stop|break|pause|stopped)( off)? for (lunch|tea|a break|a rest)$|^with no (halts?|stops?|breaks?|(seasonal|clock|further) changes)( anywhere)?$|^(and )?(is |are |was )?(itself )?not (itself )?(being |be |to be )?(counted|included|adjusted|touched|changed|altered|corrected)$|^(in )?(does not|do not|did not|not|is not|are not) (count|counted|included)$|^(and )?(is |are )?(put|set) (right|to the (right|correct|true) time)( again)?$|^so (he|she|they|we|i|you) leaves? it as it is$|^so that it shows the (true|right|correct) time$|^and never at weekends$|^when (it|the [a-z]+) (is|was|does|did) (not )?(closed|shut|sit|open|work)$|^which (is|was|are) (a holiday|holidays|closed days)$|^(and )?(then )?(it )?(carries on|goes on|went on|continues|continued) (at the same (speed|rate)|to (gain|lose) as before|as before)$|^as before$|^non-stop$|^(expected )?to meet$|^(does|did|do|will|would) (he|she|it|they) (land|arrive|finish|stop|meet|pass)$|^(and )?(then )?((they|both|all) )+(keep|carry|go|work|stay)( going| working| on| at it)? until the [a-z]+ (is|was) ([a-z]+ed|done|complete)$"
        ),
        // The day that is counted from, the arrival, the time of being ready.
        re!(
            r"^after (its |the |his |her |their )?(hand-in|arrival|submission|receipt|delivery|filing|lodging)$|^after (it|he|she|they) (is |was |takes |took |handed )?(it |them )?(handed |taken )?in$|^on which (it|they) (is|are|was|were) (received|filed|lodged|submitted)$|^(on (its |the |his |her )?arrival|at the landing|to get (here|there)|when (he|she|it|they|you|i) (arrives?|lands?|got up|touches down|touched down)( there)?|at the moment (he|she|it|they) (arrives?|lands?))$|^(at or (after|before) )?the (time|moment) (of being ready|(he|she|you|i|it|they) (is|are|am) ready|it leaves)$|^at or (after|before) the (time|moment) (of being ready|(he|she|you|i|it|they) (is|are|am) ready|it leaves)$|^if it leaves at the (time|moment) you are ready or later$|^at the (exact |very )?(time|moment|minute) (you|he|she|they|i) (are|is|am) ready( can( still)? be (caught|boarded))?$|^(is )?(not|no) (earlier|sooner|later) than the (time|moment) (i|you|he|she|they) (get|gets) (to it|there)$|^when(ever)? (more than one|several|two or more|both|all)( of them| of these)? (is|are) (working|[a-z]+ing)$|^as (early|soon|quickly) as (possible|(you|he|she|they|we|i) (can|could))$|^as (possible|(you|he|she|they|we|i) (can|could))$|^at the (time|moment) (you|he|she|they|i) (get|gets|are|is) (there|ready) or later$"
        ),
        // Labels and openings.
        re!(
            r"^(please )?(give your )?(answer|answer like this)$|^(e g|for example|(at |in )?(the )?local time|(her|his|my|its) local time|nothing else|required|given|please|schedule|timeline|data|report|rule|fact|example|later|last|workers|answer format|initially|determine|(sequence of )?events|for reference|(help with a )?(question|puzzle)|its destination|one of them|the other|(travel )?plan|processing rule|(and )?only that one|answers|hi all|destination|at (a|the) [a-z]+ (shop|office|desk|bank|clinic|library|workshop)|origin|time of passing|(and )?(answer|reply)|(and )?at what (local )?time|solo times?( for the whole [a-z]+)?)$"
        ),
    ];
    shapes.iter().any(|shape| shape.is_match(words))
}

/// "Two bricklayers", "with all three clerks present".
fn company(words: &str) -> bool {
    let shape = re!(
        r"^(my |the )?(two|three|four) [a-z]+s( are involved)?$|^(with )?all (two|three|four)( [a-z]+s)?( present| start| begin)?$"
    );
    shape.is_match(words)
        && !words.contains("exception")
        && !words.contains("time")
        && !words.contains("thing")
}

/// A sentence that only names the kind of problem: "the train round".
pub(super) fn heading(line: &Line) -> bool {
    let n = line.toks.len();
    !line.asks && !figured(line) && n < 5 && TITLES.contains(&line.text(n.wrapping_sub(1)))
}

/// Nouns that name no thing or place. A clause that holds nothing firmer
/// says how the rest is meant: "by the old rules", "in a manner of speaking".
const ABSTRACT: &[&str] = &[
    "order",
    "pause",
    "break",
    "delay",
    "hitch",
    "gap",
    "accident",
    "way",
    "end",
    "part",
    "sense",
    "rest",
    "whole",
    "main",
    "beginning",
    "start",
    "time",
    "times",
    "theory",
    "principle",
    "past",
    "opposite",
    "reverse",
    "contrary",
    "moment",
    "while",
    "future",
    "first",
    "last",
    "other",
    "others",
    "most",
    "least",
    "average",
    "side",
    "case",
    "manner",
    "fashion",
    "direction",
    "exception",
    "difference",
    "change",
    "mistake",
    "error",
    "half",
    "dark",
    "meantime",
    "hurry",
    "word",
    "guess",
    "pinch",
    "day",
    "hour",
    "minute",
    "week",
    "turn",
    "step",
    "bit",
    "lot",
    "one",
    "ones",
];

/// Where and what for, before the story starts: "in a garden", "for the kids".
fn scene(words: &str) -> bool {
    let place = re!(
        r"^(and )?(for|in|on|with|to) an? ([a-z'-]+ )?[a-z'-]+$|^(and )?(for|in|on|at|with|to) (the|my|his|her|your|our|their|its) ([a-z'-]+ )?[a-z'-]+$|^are [a-z]+ing( the| a| an)?( [a-z]+){1,2}$|^(help with a |[a-z]+ |[a-z]+ [a-z]+ )?(puzzle|question|homework|sums|corner|round)( for you lot)?$"
    );
    let job = re!(r"^[a-z]+ an? ([a-z]+ )?[a-z]+$").is_match(words)
        && !words.split(' ').next().is_some_and(|w| JOINTS.contains(&w));
    (place.is_match(words) || job) && !words.split(' ').any(|w| ABSTRACT.contains(&w))
}

/// A clause hung on a sentence with figures ("or so they say", "but only on
/// paper") that names nothing the problem has. Such a part may take back
/// all that stands before it.
fn hung(page: &Page, l: usize, line: &Line, said: &Said, opening: bool) -> bool {
    let hollow = |w: &str| {
        PLAIN.contains(&w)
            || JOINTS.contains(&w)
            || matches!(
                w,
                "only"
                    | "possible"
                    | "told"
                    | "known"
                    | "considered"
                    | "described"
                    | "stated"
                    | "measured"
                    | "listed"
                    | "quoted"
                    | "assumed"
                    | "working"
                    | "work"
                    | "later"
                    | "earlier"
                    | "early"
                    | "soon"
                    | "day"
                    | "long"
                    | "supposed"
                    | "ever"
                    | "given"
                    | "taken"
                    | "always"
                    | "way"
                    | "up"
            )
    };
    let calm = calmed(line);
    let quiet = !line.asks && !figured(line);
    let solid = |i: usize| {
        let Some(tok) = line.toks.get(i) else {
            return false;
        };
        let text = tok.text.as_str();
        // "At first", "except the first time".
        let vague = tok.text == "first" && (line.before(i) == "at" || line.text(i + 1) == "time");
        let firm = [
            "day",
            "one",
            "ones",
            "order",
            "side",
            "direction",
            "lot",
            "start",
            "end",
            "time",
        ]
        .contains(&text);
        let airy = ABSTRACT.contains(&text) && !firm
            || matches!(
                text,
                "take"
                    | "want"
                    | "wants"
                    | "rules"
                    | "speaking"
                    | "hear"
                    | "heard"
                    | "asked"
                    | "told"
                    | "lie"
                    | "old"
                    | "now"
                    | "by"
                    | "before"
            );
        // "Every second time", "on second thoughts", "with one exception".
        let turn = text == "second"
            && matches!(line.text(i + 1), "time" | "one" | "day" | "thoughts")
            || line.text(i + 1) == "exception";
        if (airy || turn) && calm.get(i) != Some(&true) {
            return false;
        }
        // "With one exception".
        let vague =
            vague
                || (few(tok)
                    && !line.toks.get(i + 1).filter(|_| !tok.stop).is_some_and(|t| {
                        said.nouns.contains(&t.text.as_str()) || echoed(page, l, t)
                    }));
        // "A red one and a blue one": known by a word used elsewhere too.
        let kind = line.before(i);
        let sorted =
            text == "one"
                && !kind.is_empty()
                && !PLAIN.contains(&kind)
                && !JOINTS.contains(&kind)
                && !risky(kind)
                && page.lines.iter().enumerate().any(|(k, x)| {
                    (0..x.toks.len()).any(|j| (k, j + 1) != (l, i) && x.text(j) == kind)
                });
        sorted
            || (!tok.word() && !vague)
            || (tok.proper() && text != "i")
            || calm.get(i) == Some(&true)
            || (quiet
                && said.deeds.contains(&text)
                && !hollow(text)
                && (text != "side" || line.before(i) == "by"))
            || said.nouns.contains(&text)
            || (CALM.contains(&text) && !hollow(text))
            || (echoed(page, l, tok) && text != "possible")
    };
    let n = line.toks.len();
    // "When it works", "before it was changed": holds only at times.
    let verbs = [
        "work", "works", "worked", "holds", "hold", "held", "changed", "changes", "moved", "broke",
        "goes", "went", "happens", "happened",
    ];
    let held = (0..n).any(|i| {
        let last = i + 2 + usize::from(matches!(line.text(i + 2), "is" | "was"));
        matches!(
            line.text(i),
            "when" | "if" | "while" | "whenever" | "before" | "until" | "unless" | "as"
        ) && matches!(
            line.text(i + 1),
            "it" | "they" | "this" | "that" | "he" | "she"
        ) && verbs.contains(&line.text(last))
            && (last + 1 == n
                || matches!(line.text(last + 1), "it" | "them" | "that")
                || line.toks.get(last).is_some_and(|t| t.stop))
    });
    // "But then it stops, both inlets stay on until the tank is full": when?
    let placed = |i: usize| {
        (0..i)
            .rev()
            .take_while(|k| !line.toks.get(*k).is_some_and(|t| t.stop) && line.text(*k) != "but")
            .any(|k| line.toks.get(k).is_some_and(|t| !t.word()))
    };
    let abrupt = (0..n).any(|i| {
        let ends = i + 2 == n || line.toks.get(i + 1).is_some_and(|t| t.stop);
        let led = matches!(
            line.before(i),
            "when"
                | "until"
                | "if"
                | "before"
                | "after"
                | "while"
                | "whenever"
                | "moment"
                | "time"
                | "instant"
                | "minute"
        );
        matches!(line.text(i), "it" | "they" | "he" | "she")
            && ends
            && !led
            && !placed(i)
            && matches!(
                line.text(i + 1),
                "stops"
                    | "stop"
                    | "stopped"
                    | "ends"
                    | "ended"
                    | "breaks"
                    | "broke"
                    | "leaves"
                    | "left"
                    | "goes"
                    | "go"
                    | "went"
                    | "closes"
                    | "opens"
            )
    });
    if held || abrupt {
        return true;
    }
    let (mut start, mut asked) = (0, false);
    for end in 1..=n {
        let stop = line.toks.get(end - 1).is_some_and(|t| t.stop);
        // "In 4 hours the first time round": nothing joins the two parts.
        let after = line
            .toks
            .get(end - 1)
            .is_some_and(|t| matches!(t.kind, Kind::Clock(_) | Kind::Span(_)))
            && matches!(
                line.text(end),
                "the" | "a" | "this" | "that" | "last" | "next"
            );
        let joint = (after || JOINTS.contains(&line.text(end)))
            && (start..end).any(|i| !JOINTS.contains(&line.text(i)) || calm.get(i) == Some(&true));
        if end < n && !stop && !joint {
            continue;
        }
        let part = start..end;
        let from = part.start;
        // "They work until it is done, with a pause": when, and how long?
        let halting = line.text(from) == "with"
            && matches!(line.text(from + 1), "a" | "an" | "some" | "one" | "several")
            && (end == n || stop)
            && part.clone().any(|i| {
                matches!(
                    line.text(i),
                    "pause"
                        | "pauses"
                        | "break"
                        | "breaks"
                        | "rest"
                        | "stop"
                        | "stops"
                        | "halt"
                        | "wait"
                        | "delay"
                )
            })
            && !part
                .clone()
                .any(|i| line.toks.get(i).is_some_and(|t| !t.word() && !few(t)));
        if halting {
            return true;
        }
        if part.clone().any(solid) {
            start = end;
            continue;
        }
        // The question itself: "when do they meet".
        let asking = line.asks
            && !asked
            && part.clone().any(|i| {
                // "On which day", but not "..., which is false".
                let relative = matches!(line.text(i + 1), "is" | "are" | "was" | "were")
                    && (i > 0 || line.text(i + 2) != "the");
                // "When it works" is no question.
                let when = line.text(i) == "when"
                    && matches!(
                        line.text(i + 1),
                        "do" | "does"
                            | "did"
                            | "is"
                            | "are"
                            | "was"
                            | "were"
                            | "will"
                            | "would"
                            | "can"
                            | "could"
                            | "exactly"
                            | "at"
                    );
                when || matches!(line.text(i), "what" | "how" | "find" | "state")
                    || (line.text(i) == "which" && !relative)
            });
        // "Halts at a siding 90 km from Alder": the rest is still to come.
        if end < n && !stop && !asking {
            continue;
        }
        start = end;
        let words = part.map(|i| line.text(i)).collect::<Vec<_>>().join(" ");
        asked = asked || asking;
        // "At its leaving time or before": the reader checks what may be caught.
        let late = words == "or later"
            && matches!(line.before(from), "ready" | "there")
            && line.has_any(&["leaves", "leaving", "departs", "departing", "departure"]);
        let sooner = words == "or earlier"
            && line.has("ready")
            && matches!(line.before(from), "time" | "leaves" | "departs");
        let caught = quiet
            && (late || sooner || matches!(words.as_str(), "or before" | "or before it" | "to it"));
        if !(asking
            || caught
            || idle(&words)
            || company(&words)
            || (quiet && opening && scene(&words)))
        {
            return true;
        }
    }
    false
}

/// "Does not count as one of the ten": the number of days told before.
fn recounted(page: &Page, line: &Line, i: usize) -> bool {
    let value = |t: &Tok| match &t.kind {
        Kind::Num(q) => q.whole(),
        Kind::Ord(n) => Some(*n),
        _ => None,
    };
    let told = line.toks.get(i).and_then(value);
    line.before(i) == "the"
        && page
            .lines
            .iter()
            .filter(|x| figured(x))
            .flat_map(|x| &x.toks)
            .any(|t| told.is_some() && value(t) == told)
}

fn sound(page: &Page, l: usize, line: &Line, said: &Said, counting: bool, opening: bool) -> bool {
    let n = line.toks.len();
    let calm = calmed(line);
    let thing = |i: usize| {
        said.nouns.contains(&line.text(i)) || line.toks.get(i).is_some_and(|t| echoed(page, l, t))
    };
    // "Here is a puzzle about ...", not "the puzzle is wrong".
    let title = (opening || n < 3)
        && (0..n).any(|i| {
            let closes = line.toks.get(i).is_some_and(|t| t.stop)
                || i + 1 == n
                || matches!(line.text(i + 1), "from" | "for" | "of" | "about" | "with");
            TITLES.contains(&line.text(i)) && closes
        });
    let alone = n == 1
        && matches!(
            line.text(0),
            "answer" | "answers" | "result" | "required" | "given" | "wanted"
        );
    // "If something departs exactly when I'm ready, I can still catch it".
    let boarding = said.nouns.contains(&"departure")
        && line.has_any(&["catch", "caught", "board", "boarded"])
        && line.has_any(&["leaves", "leaving", "departs", "departing"]);
    let anchored = alone || boarding || calm.contains(&true) || title || (0..n).any(thing);
    let denies = |w: &str| {
        matches!(
            w,
            "not"
                | "no"
                | "none"
                | "neither"
                | "never"
                | "nobody"
                | "nothing"
                | "without"
                | "nor"
                | "cannot"
        ) || w.ends_with("n't")
    };
    let counts = |w: &str| {
        matches!(
            w,
            "count" | "counts" | "counted" | "counting" | "include" | "included" | "includes"
        )
    };
    let denial = (0..n).any(|i| !calm.get(i).is_some_and(|c| *c) && denies(line.text(i)));
    let allowed = line.toks.iter().any(|t| {
        (DENIED.contains(&t.text.as_str())
            && (t.text != "part" || line.has_any(&["take", "takes", "took"])))
            || (counting && counts(&t.text))
    });
    if !anchored || (denial && !allowed) {
        return false;
    }
    // "A friend helps them the whole time".
    if line.has_any(&["helps", "helped", "assists", "assisted"]) {
        return false;
    }
    if unplaced(page, l, line, denial) || (counting && uncounted(line)) {
        return false;
    }
    (0..n).all(|i| {
        let (text, before, next) = (line.text(i), line.before(i), line.text(i + 1));
        let label = |i: usize| {
            line.toks.get(i).is_some_and(|t| {
                t.cap && t.text.bytes().any(|b| b.is_ascii_digit()) && echoed(page, l, t)
            })
        };
        if calm.get(i) == Some(&true) || label(i) {
            return true;
        }
        if !title && !spoken(page, l, line, i, said, opening) {
            return false;
        }
        match text {
            // "The slow clock is the fast one".
            "one"
                if i > 2
                    && line.text(i - 2) == "the"
                    && matches!(line.text(i - 3), "is" | "was") =>
            {
                false
            }
            // "One another", "more than one of them is working", "a big one";
            // before the story starts also "one water tank".
            "one" => {
                next == "another"
                    || before == "than"
                    || matches!(before, "normal" | "usual" | "ordinary" | "standard")
                    || (opening
                        && !(DEEDS.contains(&before) && !matches!(before, "has" | "have" | "had"))
                        && !matches!(
                            next,
                            "" | "day"
                                | "date"
                                | "hour"
                                | "week"
                                | "year"
                                | "month"
                                | "minute"
                                | "time"
                        )
                        && !SAFE.contains(&next)
                        && !BONDS.contains(&next)
                        && !risky(next))
                    || (opening
                        && matches!(line.text(i.wrapping_sub(2)), "a" | "an")
                        && !SAFE.contains(&before)
                        && !risky(before))
                    || (opening && said.nouns.contains(&line.text(i + 2)) && line.has("there"))
                    || (KNOWN.contains(&before)
                        && page
                            .lines
                            .iter()
                            .enumerate()
                            .any(|(k, x)| k != l && x.has(before)))
                    || i.checked_sub(1)
                        .and_then(|k| line.toks.get(k))
                        .is_some_and(|t| echoed(page, l, t))
            }
            "another" => before == "one",
            "first" if i == 0 || line.toks.get(i - 1).is_some_and(|t| t.stop) => {
                matches!(next, "i" | "you" | "we" | "take") || thing(i + 1)
            }
            "first" | "second" | "third" => thing(i + 1),
            "last" => {
                line.has("until") && before == "the" && !SAFE.contains(&next) && !next.is_empty()
            }
            "other" => {
                before == "each"
                    || matches!(
                        next,
                        "times" | "time" | "track" | "direction" | "interruptions" | "changes"
                    )
            }
            "more" => {
                (before == "when" && next == "than")
                    || matches!(next, "breaks" | "stops" | "pauses")
            }
            // "They all run at the same rate" says something new; "each keeps
            // the same rate throughout" and "the same rate as before" do not.
            "same" if matches!(next, "rate" | "speed" | "pace" | "steady" | "constant") => {
                let single = line.has_any(&["each", "its", "his", "her"])
                    && line.has_any(&["all", "always", "throughout"]);
                single
                    || line.has_any(&["continues", "continue", "continued", "goes", "went"])
                    || (line.has("as") && line.has("before"))
                    || (before == "the"
                        && matches!(line.text(i.wrapping_sub(2)), "stay" | "always" | "stays"))
            }
            "same" => {
                matches!(next, "time" | "moment" | "day" | "instant")
                    || (before == "the"
                        && matches!(line.text(i.wrapping_sub(2)), "stay" | "always" | "stays"))
            }
            "much" => before == "how",
            // "Bigger than they thought".
            "than" => matches!(before, "more" | "later" | "earlier"),
            "several" => matches!(before, "when" | "whenever"),
            "otherwise" | "tomorrow" => i == 0,
            // "Works on weekdays only".
            "only" => {
                (i + 1 == n && before.ends_with('s'))
                    || line.has_any(&["corrected", "reset", "adjusted"])
            }
            "all" => !denies(before),
            "true" | "real" => matches!(next, "time" | "hour"),
            // "The day after", "the one before": which one is that?
            "after" | "before" if i + 1 == n => matches!(before, "as" | "or"),
            "past" if i + 1 == n => false,
            "that" | "this" if i + 1 == n && matches!(before, "after" | "before") => false,
            // "Left out", "leave it out", "a day out".
            "out" => {
                !matches!(before, "day" | "hour" | "minute" | "is" | "are")
                    && !(1..=3).any(|b| {
                        i.checked_sub(b).is_some_and(|k| {
                            matches!(line.text(k), "left" | "leave" | "leaves" | "leaving")
                        })
                    })
            }
            // A connection that is caught "if you are ready".
            "if" => {
                line.has_any(&["ready", "exactly"])
                    && line.has_any(&[
                        "catch", "caught", "board", "boarded", "take", "make", "made",
                    ])
            }
            "again" | "once" | "ones" | "others" | "right" | "false" | "less" | "back" => false,
            _ if counts(text) => counting && (denial || line.has("zero")),
            _ if line
                .toks
                .get(i)
                .is_some_and(|t| matches!(t.kind, Kind::Num(_))) =>
            {
                matches!(text, "two" | "three" | "four" | "five")
                    || said.nouns.contains(&before)
                    || (counting && recounted(page, line, i))
            }
            // "No later than", "at its leaving time or earlier".
            "earlier" | "later" => matches!(before, "no" | "not" | "or"),
            "early" => before == "as",
            "how" => next == "much",
            "suppose" | "imagine" | "picture" | "consider" => i == 0 && opening,
            _ => !risky(text) || PLACED.contains(&text) || denies(text),
        }
    })
}
