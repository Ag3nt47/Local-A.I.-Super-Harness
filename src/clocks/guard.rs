//! The questions behind an answer: does the sentence that asks want what the
//! tool worked out, is every exception, range, repeat and joined-in subject
//! part of what was read, and is the reply wanted in a layout the tool can
//! write? The readers look for what they know; this check looks for the ways
//! a sentence can turn their reading round, and any one of them means that
//! the question is left to the model.

use super::common::Form;
use super::plain::{singular, Page};
use super::read::{akin, Kind, Line, Tok};

/// The families, in the order both readers list their tools.
const TANK: usize = 0;
const GANG: usize = 1;
const TRIP: usize = 2;
const SLIP: usize = 3;
const YEARLY: usize = 4;
const DESK: usize = 5;
const RAILS: usize = 6;
const HOPS: usize = 7;

/// A sentence as one string: values stand as marks such as `<clock>`, a name
/// inside a sentence starts with `@`, and a pause is a comma of its own.
fn written(toks: &[Tok]) -> String {
    let mut out = String::new();
    for tok in toks {
        if !out.is_empty() {
            out.push(' ');
        }
        let small = tok.text.bytes().all(|b| b.is_ascii_alphabetic());
        match &tok.kind {
            Kind::Word if tok.proper() && tok.text != "i" => {
                out.push('@');
                out.push_str(&tok.text);
            }
            Kind::Word => out.push_str(&tok.text),
            Kind::Num(_) if small => out.push_str(&tok.text),
            Kind::Num(_) if tok.text.len() == 4 => out.push_str("<year>"),
            Kind::Num(_) => out.push_str("<num>"),
            Kind::Ord(_) => out.push_str("<ord>"),
            Kind::Clock(_) => out.push_str("<clock>"),
            Kind::Span(_) => out.push_str("<span>"),
            Kind::Day(_) => out.push_str("<day>"),
            Kind::Month(_) => out.push_str("<month>"),
            Kind::Dist(..) => out.push_str("<dist>"),
            Kind::Speed(..) => out.push_str("<speed>"),
            Kind::Iso(_) => out.push_str("<iso>"),
            Kind::Past(_) => out.push_str("<past>"),
        }
        if tok.stop {
            out.push_str(" ,");
        }
    }
    out
}

/// Whether the reply is wanted in exactly the layout the tools write. A
/// sample such as "Monday, 09:05" or "Answer: HH:MM" asks for more.
fn layout(task: &str, form: Form) -> bool {
    let labelled = re!(
        r#"([A-Za-z]+) ?[:=]\s*["'`*]*(?:HH:MM|YYYY-MM-DD|hh:mm|yyyy-mm-dd|\d\d:\d\d|(?:Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day,? )"#
    );
    // "Answer: HH:MM" as a whole sentence tells how to answer; inside a
    // sentence the word is part of the reply.
    let plain = [
        "format", "form", "style", "layout", "notation", "this", "follows", "pattern", "shape",
        "only",
    ];
    let leads = ["answer", "reply", "output", "response"];
    for found in labelled.captures_iter(task) {
        let (Some(whole), Some(word)) = (found.get(0), found.get(1)) else {
            return false;
        };
        let before = task
            .get(..whole.start())
            .unwrap_or("")
            .trim_end_matches(' ');
        let opens = before.is_empty() || before.ends_with(['.', '?', '!', '\n', ';']);
        let word = word.as_str().to_ascii_lowercase();
        if !(plain.contains(&word.as_str()) || (opens && leads.contains(&word.as_str()))) {
            return false;
        }
    }
    // "Friday 08:05 local time", "HH:MM hours": more than the bare value.
    let trailed = re!(
        r#"(?:HH:MM|\d\d:\d\d|YYYY-MM-DD)["']? (?:local|hours|hrs|h\b|am\b|pm\b|a\.m|p\.m|o'clock|UTC|GMT)"#
    );
    if instructed(task).any(|part| trailed.is_match(part)) {
        return false;
    }
    let dressed = re!(
        r#"(?i)[\[<{]\s*(?:hh:mm|yyyy-mm-dd)|\b(?:as|form|format|like|style) \((?:hh:mm|yyyy)|\bthe word\b"#
    );
    // "In the form Finish HH:MM": a capital in mid-sentence is a label.
    let headed =
        re!(r#"[a-z,:] ["']?([A-Z][a-z]+) ["']?(?:at |on |is )?(?:HH:MM|YYYY-MM-DD|hh:mm)"#);
    let named = headed
        .captures_iter(task)
        .any(|c| !matches!(c.get(1).map(|m| m.as_str()), Some("Weekday" | "Day")));
    if dressed.is_match(task) || named {
        return false;
    }
    if form != Form::DayClock {
        return true;
    }
    let sample = re!(
        r#"(?i)\b(?:example|e\.g\.|instance|like|like this|as in|such as|style|form|format|pattern|pattern of)[,:]? ["'(]*((?:mon|tue|wed|thu|fri|sat|sun)[a-z]*\W{0,3}(?:(?:at|on|the|and)\W+)?\d{1,2}[:.]\d\d)"#
    );
    let exact = re!(r"^(?:Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day \d\d:\d\d$");
    sample
        .captures_iter(task)
        .all(|c| c.get(1).is_some_and(|m| exact.is_match(m.as_str())))
}

/// The sentences that say how to reply.
fn instructed(task: &str) -> impl Iterator<Item = &str> {
    let how = re!(
        r"(?i)\b(?:reply|answer|respond|write|give|format|form|example|state|output|present|return)\b"
    );
    task.split_inclusive(['?', '\n', '.'])
        .filter(move |part| how.is_match(part))
}

/// Words that a question about any of the families may use.
const ASKING: &[&str] = &[
    "a",
    "an",
    "the",
    "is",
    "are",
    "was",
    "were",
    "be",
    "been",
    "will",
    "would",
    "do",
    "does",
    "did",
    "has",
    "have",
    "it",
    "its",
    "this",
    "that",
    "these",
    "they",
    "their",
    "he",
    "she",
    "you",
    "your",
    "i",
    "my",
    "we",
    "our",
    "there",
    "here",
    "at",
    "on",
    "in",
    "of",
    "to",
    "by",
    "for",
    "from",
    "and",
    "or",
    "when",
    "what",
    "what's",
    "which",
    "time",
    "times",
    "moment",
    "instant",
    "day",
    "date",
    "exactly",
    "precisely",
    "clock",
    "clocks",
    "o'clock",
    "tell",
    "me",
    "can",
    "could",
    "please",
    "know",
    "find",
    "determine",
    "calculate",
    "compute",
    "work",
    "out",
    "state",
    "give",
    "required",
    "wanted",
    "so",
    "then",
    "local",
    "expected",
    "itself",
    "finally",
    "eventually",
    "whole",
    "entire",
    "just",
    "all",
    "both",
    "two",
    "three",
    "four",
    "that's",
];

/// Words that move a question away from what the story leads up to, even
/// when the story has used them.
const AWAY: &[&str] = &[
    "first", "next", "previous", "last", "other", "another", "half", "halfway", "before", "after",
    "until", "since", "again", "start", "starts", "started", "starting", "begin", "begins",
    "began", "begun", "open", "opens", "opened", "opening", "close", "closes", "closed", "closing",
    "shut", "shuts", "stop", "stops", "stopped", "turned", "switched", "off", "leave", "leaves",
    "left", "depart", "departs", "return", "returns", "resume", "resumes", "break", "lunch",
    "without", "with", "if", "had", "alone", "instead", "not", "never", "no", "how", "eve", "now",
    "empty", "count", "counted", "counts", "hand-in", "same", "most", "part",
];

/// The part of a sentence that says what is wanted: from its question word
/// on, and without a condition told after it.
fn wanted(line: &Line) -> &[Tok] {
    let aux = [
        "do", "does", "did", "is", "are", "was", "were", "will", "would", "can", "could", "has",
        "have",
    ];
    let from = (0..line.toks.len())
        .find(|i| match line.text(*i) {
            "what" | "which" | "how" | "what's" | "find" | "state" | "determine" | "calculate"
            | "work" | "required" => true,
            "when" => *i == 0 || aux.contains(&line.text(i + 1)),
            _ => false,
        })
        .unwrap_or(0);
    let to = (from..line.toks.len())
        .find(|i| {
            *i > from
                && matches!(
                    line.text(*i),
                    "given" | "assuming" | "supposing" | "since" | "using"
                )
        })
        .unwrap_or(line.toks.len());
    line.toks.get(from..to).unwrap_or(&[])
}

/// Whether a word is one the story, not the question, has used.
fn told(page: &Page, word: &str) -> bool {
    page.lines
        .iter()
        .filter(|l| !l.asks)
        .any(|l| l.toks.iter().any(|t| t.word() && kindred(&t.text, word)))
}

/// Words of one family: "calibrate" and "calibration", "dispatched" and "dispatch".
fn kindred(a: &str, b: &str) -> bool {
    let shared = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    akin(a, b) || shared >= 6
}

/// Whether every word of the question is one it may use: a word of asking,
/// a word of the family, or a thing the story told of.
fn about(page: &Page, toks: &[Tok], own: &[&str]) -> bool {
    let counted = |t: &Tok| matches!(t.kind, Kind::Ord(_));
    !toks.iter().any(counted)
        && toks.iter().filter(|t| t.word()).all(|t| {
            let text = t.text.as_str();
            own.contains(&text)
                || ASKING.contains(&text)
                || (!AWAY.contains(&text) && told(page, text))
        })
}

/// The things a job is done to: "tile a hall", "mow the meadow", "for the wall".
fn jobs(page: &Page) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in page.lines.iter().filter(|l| l.spans() > 0) {
        for i in 1..line.toks.len() {
            let led = matches!(line.before(i), "a" | "an" | "the" | "whole" | "entire");
            if let Some(tok) = line.toks.get(i).filter(|t| led && t.word() && !t.proper()) {
                found.push(tok.text.clone());
            }
        }
    }
    found
}

/// More than the one job the rates were told for: "two such halls", "the
/// first of two halls", "another hall".
fn repeated(page: &Page) -> bool {
    let jobs = jobs(page);
    let more = [
        "another", "second", "other", "next", "each", "every", "first", "both", "several", "two",
        "three", "four", "bigger", "larger", "smaller", "twice", "third",
    ];
    page.lines.iter().any(|line| {
        (0..line.toks.len()).any(|i| {
            let Some(tok) = line.toks.get(i).filter(|t| t.word()) else {
                return false;
            };
            let several = jobs.iter().any(|j| {
                *j != tok.text && (*j == singular(&tok.text) || format!("{j}s") == tok.text)
            });
            let further = jobs.contains(&tok.text)
                && (1..=2).any(|b| {
                    i.checked_sub(b)
                        .is_some_and(|k| more.contains(&line.text(k)))
                });
            several || further
        })
    })
}

/// Someone or something that joins in what was just told of another: "and so
/// does Ben", "P is reset too", "along with the drain".
fn joining(text: &str) -> bool {
    re!(
        r"\b(?:so|as) (?:does|do|did|is|are|has|have|will)\b|\b(?:does|do|did|is|are|@\S+) (?:too|also|likewise|as well)(?: ,|$)|(?:^| )too(?: |$)|\blikewise\b|\b(?:along|together|same) with (?:the |@)|\blike (?:the |@)|\bas well as\b|\b(?:does|do|did|is|are) (?:exactly )?the same(?: ,| thing|$)|\bthe same (?:is|goes|happens|holds)\b"
    )
    .is_match(text)
}

/// "Everyone but Cy", "every day bar Sunday", "used to be".
fn excepted(text: &str) -> bool {
    re!(
        r"\b(?:every|each|all|any|both|everyone|everybody|everything|nobody|none|nothing|anyone|anything|one|daily|week|days?)(?: [^ ,<]+){0,3} (?:but|bar|save|barring|except|excepting)(?: [^,]|$)|\bused to\b"
    )
    .is_match(text)
}

/// A clock time that is only a bound: "after 08:00", "by 10:00".
fn bounded(text: &str) -> bool {
    re!(r"\b(?:after|before|by|since|around|about|past|near|towards|nearly|almost) <clock>")
 .is_match(text)
        || re!(r"\b(?:at|at the) (?:earliest|latest|soonest|least|most|best)\b|\bnot before\b|\b(?:no|not) (?:earlier|later|sooner) than\b").is_match(text)
}

/// The same for a traveller, whose "at or before its departure" is a rule.
fn early(text: &str) -> bool {
    re!(r"\b(?:after|before|by|since|around|about|past|near|towards|nearly|almost) <clock>")
        .is_match(text)
}

/// A question about another world: "would it be full without the drain".
fn supposed(text: &str) -> bool {
    re!(r"\b(?:should|might)\b|\bwould\b.*\b(?:if|without|with|had|were|using|unless)\b|\bhow (?:long|far|many|much|often|fast|late)\b").is_match(text)
}

/// A second thing asked in one breath: "is it answered, and on what weekday".
fn doubled(text: &str) -> bool {
    re!(r"\band(?: then)?(?: on| at| in| by)? (?:what|which|who|how|why|where|when|then)\b")
        .is_match(text)
}

/// Rates that are not each device's own: "pumps A and B together", "with
/// both pumps on", or a rate for more than the one vessel.
fn pooled(text: &str) -> bool {
    let shared = re!(
        r"\b(?:together|plus|jointly|in addition|as well|helping|alongside|combined|against|despite|in spite)\b"
    );
    let driven = re!(
        r"\bwith (?:[^,<]|<num>)*\b(?:on|open|opened|running|going|flowing|working|run)\b|\band (?:the|both|all|either)\b[^,<]* (?:is|are) (?:on|open|running|going|flowing|working)\b|\b(?:while|when|whenever|if) (?:the|both|all|either|one|another|every|two)\b[^,<]*\b(?:on|open|opened|running|going|flowing|working|run|flow|work)(?: ,| <|$)"
    );
    // "With pump A off" and "with one pump off": what of the others?
    let partial = re!(
        r"\bwith (?:[^,<]* )?(?:one|either|only|neither|@[a-z0-9]|<num>)(?: [^,<]*)? (?:off|shut|closed|stopped)\b"
    );
    let several = re!(
        r"\b(?:fill|fills|filling|empty|empties|emptying|drain|drains) (?:two|three|four|another|half|most|part|several|every|each)\b"
    );
    [shared, driven, partial, several]
        .iter()
        .any(|shape| shape.is_match(text))
}

/// Drift counted by something other than true time: "every hour it shows".
fn skewed(text: &str) -> bool {
    let named = re!(r"\bhour (?:that|which) (\S+)(?: (\S+))?");
    let passing = |w: &str| matches!(w, "passes" | "elapses" | "goes");
    let owned = named.captures_iter(text).any(|c| {
        let word = |k: usize| c.get(k).map_or("", |m| m.as_str());
        !(passing(word(1)) || word(1) == "really" && passing(word(2)))
    });
    owned
        || re!(
            r"\bhours? (?:it|shown|displayed|indicated|counted|by|on|as|to|against|relative|until|after|before|when|during|except|@\S+ (?:shows|reads|displays))\b|\bhours? of (?:its|his|her|their|the|@)|\b(?:indicated|displayed|shown|own) hour|\b(?:every|each) (?:other|second|two|<ord>)\b|<span> (?:against|relative|compared|behind|ahead)|\b(?:its|their) own (?:dial|face|reading|time|reckoning|hours?)\b|\bby (?:its|their|the other)\b"
        )
        .is_match(text)
}

/// A clock put right in a sentence that does not say when.
fn mended(text: &str) -> bool {
    re!(r"\b(?:reset|resets|corrected|synchronised|synchronized|repaired|put right|set right)\b")
        .is_match(text)
        && !text.contains("<clock>")
        && !re!(r"\b(?:not|never|no|neither|nor|none|only|without)\b|n't\b").is_match(text)
}

/// A date without its year that is one end of a range, one of several
/// choices, or taken back again.
fn ranged(text: &str) -> bool {
    let bounds = re!(
        r"\b(\S+) (?:to|through|until|till|from|between|or|near|after|before|by|of|since|than|about|around|either|possibly|perhaps|maybe|week|the) (?:(?:<num>|<ord>) (?:of )?<month>|<month> (?:<num>|<ord>))(?: (<year>)|\b|$|,| )"
    );
    let denial = re!(r"\b(?:not|never|nor|neither)\b|n't\b").is_match(text);
    let bound = bounds.captures_iter(text).any(|c| {
        let whole = c.get(0).map_or("", |m| m.as_str());
        let aside = whole.starts_with("apart from ") || whole.starts_with("aside from ");
        // "Not on 14 April or 1 May": neither day.
        let either = denial && whole.contains(" or ");
        c.get(2).is_none() && !aside && !either
    });
    let onward = re!(
        r"(?:<month>|<month> (?:<num>|<ord>)) (?:to|through|until|till|onwards|onward|inclusive|rather)\b"
    );
    let undone = re!(
        r"\b(?:closed|shut|closes|shuts|except|excluding)\b.*\b(?:not|open)(?: on)? (?:(?:<num>|<ord>) (?:of )?<month>|<month> (?:<num>|<ord>))"
    );
    bound || onward.is_match(text) || undone.is_match(text)
}

/// "25 December - 1 January" in the text as it was typed, where a dash would
/// otherwise look like any other pause.
fn dashed(task: &str) -> bool {
    re!(r"(?i)\b(?:january|february|march|april|may|june|july|august|september|october|november|december)(?: \d{1,2})?\s*(?:-|\x{2013}|\x{2014})\s*(?:\d|(?:january|february|march|april|may|june|july|august|september|october|november|december)\b)").is_match(task)
}

/// Working days, or the day they are counted from, that are not told outright.
fn unsettled(text: &str) -> bool {
    let week = re!(
        r"\b(?:but|bar|save|except|excepting|without|barring|minus|for) (?:on |every |a )?<day>|\bbetween <day> and\b|\b(?:every|each|all|any|daily)(?: [^ ,<]+){0,3} <day>(?: |$)"
    );
    let count = re!(
        r"\b(?:about|around|nearly|almost|roughly|within|before|by|after|than|least|most) (?:the )?(?:<ord>|<num>) (?:working|business|open)\b"
    );
    let start = re!(
        r"\b(?:after|before|by|since|from|until|of|around|about) (?:<day> ?,? ?)?(?:(?:<num>|<ord>) (?:of )?<month>|<month> (?:<num>|<ord>))(?: ,)? <year>"
    );
    [week, count, start].iter().any(|s| s.is_match(text))
}

/// A question about the day that was told: "on what date is it lodged?" of
/// something "lodged on Tuesday 24 March 2026".
fn handed_in(page: &Page, line: &Line) -> bool {
    if !line.asks {
        return false;
    }
    let mut starts = Vec::new();
    for told in page.lines.iter().filter(|l| !l.asks) {
        let Some(month) = told
            .toks
            .iter()
            .position(|t| matches!(t.kind, Kind::Month(_)))
        else {
            continue;
        };
        let dated = (month..month + 3).any(|i| told.toks.get(i).is_some_and(|t| t.text.len() == 4));
        let verb = (0..month)
            .rev()
            .filter_map(|i| told.toks.get(i))
            .find(|t| t.word() && !matches!(t.text.as_str(), "on" | "at" | "in" | "of" | "the"));
        starts.extend(verb.filter(|t| dated && t.text.ends_with("ed")));
    }
    wanted(line)
        .iter()
        .any(|t| t.word() && starts.iter().any(|verb| akin(&verb.text, &t.text)))
}

/// More than one day of the month, or a day only told from it: "the first
/// and third Sunday", "the day after the third Sunday".
fn several_days(text: &str) -> bool {
    re!(
        r"\b(?:and|or|to|from|until|after|before|by|of|than|around|near|both|every|each|following|preceding)(?: the)? (?:<ord>|last|final) <day>|<ord> ?,? (?:and|or|to)(?: the)? (?:<ord>|last|final)|<ord> , <ord>"
    )
    .is_match(text)
}

/// A halt that is told of more than one place, or that the train may not
/// leave again as it came.
fn halting(text: &str) -> bool {
    if re!(r"\b(?:single|shared|share|sharing)\b.*\b(?:track|line)\b|\bone track(?: ,|$)")
        .is_match(text)
        && !re!(r"\bsingle track (?:for|in|per) each\b").is_match(text)
    {
        return true;
    }
    if re!(r"\bspeed of (?:the|its|an?|that|@)").is_match(text) {
        return true;
    }
    let repeats = re!(r"\b(?:every|each) (\S+)");
    let known = [
        "direction",
        "other",
        "way",
        "track",
        "train",
        "of",
        "has",
        "end",
    ];
    if repeats
        .captures_iter(text)
        .any(|c| c.get(1).is_some_and(|m| !known.contains(&m.as_str())))
    {
        return true;
    }
    let Some(at) = text.find("<span>") else {
        return false;
    };
    let after = text.get(at + "<span>".len()..).unwrap_or("");
    // "A 13-minute stop 42 km from Corrie" names the halt itself.
    let after = [" stop", " wait"]
        .iter()
        .find_map(|noun| after.strip_prefix(noun))
        .unwrap_or(after);
    let loose = re!(
        r"\b(?:over|about|around|to|within|under|than|nearly|almost|near|roughly|some|least|most) <dist>|\b(?:after|until|within|over|under|least|most|than|to|about|every) <span>|<span> (?:at a time|per)\b|\b(?:both|neither|all|they)\b|\beach (?:train|of|halts?|stops?|waits?)\b"
    );
    let ending = re!(
        r"\b(?:stays?|remains?|terminates?|ends?|returns?|turns?|back|parked|reverses?|branch|slowly|slows?|stops?|waits?|there)\b"
    );
    // "... and then heads for Alder", where it came from.
    let homeward = re!(r"\b(?:leaves|leave|departs|depart|from|of) @(\S+)")
        .captures(text)
        .and_then(|c| c.get(1))
        .is_some_and(|m| {
            ["for", "to", "towards", "toward"]
                .iter()
                .any(|lead| after.contains(&format!("{lead} @{}", m.as_str())))
        });
    loose.is_match(text) || ending.is_match(after) || homeward
}

/// The words that name the trains: those before a verb of leaving or before
/// the word "train" itself.
fn titles(page: &Page) -> Vec<String> {
    let verbs = [
        "leaves", "leave", "left", "departs", "depart", "departed", "sets", "set", "pulls",
        "pulled", "starts", "started", "begins", "heads", "train", "service", "also",
    ];
    let mut found = Vec::new();
    for line in page.lines.iter().filter(|l| !l.asks) {
        for v in (1..line.toks.len()).filter(|v| verbs.contains(&line.text(*v))) {
            for k in (v.saturating_sub(3)..v).rev() {
                let Some(tok) = line.toks.get(k).filter(|t| t.word() && !t.stop) else {
                    break;
                };
                if matches!(tok.text.as_str(), "a" | "an" | "the" | "and" | "at") {
                    break;
                }
                found.push(tok.text.clone());
            }
        }
    }
    found
}

/// Whether a question about two trains asks when they pass, or when one is
/// at the end of its way, and not about a signal, a siding or a bridge.
fn meeting(page: &Page, toks: &[Tok]) -> bool {
    let titles = titles(page);
    let own = [
        "pass", "passes", "meet", "meets", "cross", "crosses", "passing", "meeting", "each",
        "other", "one", "another", "train", "trains", "services", "service", "reach", "reaches",
        "arrive", "arrives", "get", "gets", "into",
    ];
    let text = written(toks);
    let placed =
        re!(r"\b(?:pass|passes|cross|crosses|meet|meets|passing|meeting) (?:the |at |in |near )?@");
    let twice = re!(r"\b(?:trains|they)\b.* (?:pass|cross|meet) (?:the|a|an|its|their)\b");
    !placed.is_match(&text)
        && !twice.is_match(&text)
        && toks.iter().all(|t| {
            let w = t.text.as_str();
            // "The first train" is known by its place in the telling.
            t.proper()
                || matches!(t.kind, Kind::Num(_))
                || (t.word()
                    && (own.contains(&w)
                        || ASKING.contains(&w)
                        || titles.iter().any(|name| name == w)))
        })
}

/// Whether the day and time are wanted for the end of the journey.
fn landing(text: &str) -> bool {
    re!(r"\b(?:lands?|landed|landing|arrives?|arrival|touch(?:es)? down|reach(?:es)?|gets? (?:in|to|there)|steps? off)\b").is_match(text)
        && !re!(r"\b(?:boards?|boarding|leaves?|leaving|departs?|departing|departure|sets? (?:off|out)|takes? off|starts?|first|second|last|next|<ord>|before|after|waits?|waiting|changes?|changing|<span>|luggage|now)\b").is_match(text)
}

/// A start told by clocks other than those of the place that is left.
fn foreign(page: &Page, line: &Line, text: &str) -> bool {
    if !text.contains("<clock>") || !text.contains("<day>") {
        return false;
    }
    let tied = |word: &str| {
        let bare = word.strip_suffix("'s").unwrap_or(word);
        page.lines.iter().any(|l| {
            l.has_any(&["ahead", "behind"])
                && l.toks
                    .iter()
                    .any(|t| t.cap && t.text.strip_suffix("'s").unwrap_or(&t.text) == bare)
        })
    };
    line.toks
        .iter()
        .any(|t| t.word() && t.proper() && t.text != "i" && !tied(&t.text))
        || re!(
            r"\bclocks? (?:in|at|of) |@\S+ clocks?\b|\bas the\b.*\bclocks?\b|\b(?:after|before|of|following|preceding) <day>|\bby (?:the )?@\S+ clocks?\b"
        )
        .is_match(text)
}

/// Feasts that a calendar question may turn to although the story told of
/// another day.
const FEASTS: &[&str] = &[
    "christmas",
    "easter",
    "boxing",
    "halloween",
    "midsummer",
    "eve",
    "mother's",
    "father's",
    "year's",
];

/// Whether the yearly question asks for the very thing whose day was told:
/// all its words are the story's, and it ends on the same thing ("the
/// harvest" is not "the harvest fair").
fn yearly_target(page: &Page, line: &Line) -> bool {
    let toks = wanted(line);
    let own = [
        "held", "take", "takes", "place", "fall", "falls", "happen", "happens", "occur", "occurs",
        "run", "leap", "year", "ordinary", "calendar", "usual", "standard", "anyone", "annual",
        "yearly", "does",
    ];
    let stated = toks
        .iter()
        .any(|t| matches!(t.kind, Kind::Ord(_) | Kind::Day(_)));
    let ruled = (0..line.toks.len()).any(|i| {
        matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Day(_)))
            && matches!(
                line.toks.get(i.wrapping_sub(1)).map(|t| &t.kind),
                Some(Kind::Ord(_))
            )
    });
    if toks
        .iter()
        .any(|t| FEASTS.contains(&t.text.as_str()) && !told(page, &t.text))
    {
        return false;
    }
    // The rule stands in the question itself: "on what date is the market
    // held, given that it takes place ...".
    if ruled && !page.lines.iter().any(|l| !l.asks && rule_in(l)) {
        return !stated;
    }
    if stated || toks.iter().any(|t| matches!(t.kind, Kind::Month(_))) {
        return false;
    }
    // "When is the railway show? It runs every year on the last Saturday":
    // only the question names it.
    let named_here = page
        .lines
        .iter()
        .any(|l| !l.asks && rule_in(l) && l.text(0) == "it");
    if named_here {
        return toks.iter().all(|t| !AWAY.contains(&t.text.as_str()));
    }
    // "The open day" is a name when the story used the two words together.
    let paired = |i: usize| {
        let pair = (toks.get(i), toks.get(i + 1));
        let (Some(a), Some(b)) = pair else {
            return false;
        };
        page.lines
            .iter()
            .filter(|l| !l.asks)
            .any(|l| (0..l.toks.len()).any(|k| l.text(k) == a.text && l.text(k + 1) == b.text))
    };
    let rest: Vec<Tok> = (0..toks.len())
        .filter(|i| !paired(*i))
        .filter_map(|i| toks.get(i).cloned())
        .collect();
    if written(toks).contains("leap day") || !about(page, &rest, &own) {
        return false;
    }
    // The last word of the thing asked about must end the thing told of.
    let plain =
        |t: &Tok| t.word() && !ASKING.contains(&t.text.as_str()) && !own.contains(&t.text.as_str());
    let Some(head) = toks.iter().rev().find(|t| plain(t)) else {
        return true;
    };
    page.lines.iter().filter(|l| !l.asks).any(|l| {
        (0..l.toks.len()).any(|i| {
            let same = l.toks.get(i).is_some_and(|t| akin(&t.text, &head.text));
            let ends = l.toks.get(i).is_some_and(|t| t.stop)
                || l.toks.get(i + 1).is_none_or(|t| {
                    !t.word()
                        || ASKING.contains(&t.text.as_str())
                        || own.contains(&t.text.as_str())
                        || matches!(
                            t.text.as_str(),
                            "always" | "every" | "each" | "once" | "goes" | "happen" | "meets"
                        )
                });
            same && ends
        })
    })
}

/// "The third Sunday of September" in a sentence.
fn rule_in(line: &Line) -> bool {
    (1..line.toks.len()).any(|i| {
        let ranked = matches!(line.toks.get(i - 1).map(|t| &t.kind), Some(Kind::Ord(_)))
            || matches!(line.before(i), "last" | "final");
        ranked && matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Day(_)))
    })
}

/// Where and how a traveller may be said to be ready.
const READY: &[&str] = &[
    "if",
    "you",
    "i",
    "he",
    "she",
    "they",
    "we",
    "it",
    "is",
    "are",
    "am",
    "be",
    "i'll",
    "i'm",
    "shall",
    "will",
    "reach",
    "reaches",
    "arrive",
    "arrives",
    "get",
    "gets",
    "turn",
    "turns",
    "up",
    "stand",
    "standing",
    "waiting",
    "starting",
    "start",
    "at",
    "on",
    "in",
    "from",
    "to",
    "the",
    "a",
    "and",
    "of",
    "here",
    "commuter",
    "traveller",
    "passenger",
    "student",
    "visitor",
    "person",
];
const HALTS: &[&str] = &[
    "stop", "station", "terminal", "pier", "quay", "dock", "harbour", "stand", "platform", "berth",
    "wharf", "jetty", "port", "halt", "depot", "airport",
];

/// Whether the one time that is no timetable says when the traveller stands
/// ready, and not a wish, a deadline or where a vehicle is.
fn ready(page: &Page) -> bool {
    page.lines.iter().all(|line| {
        let served = line.has_any(&["every", "each", "intervals", "interval"])
            || line.spans() > 0
            || line.toks.iter().any(|t| matches!(t.kind, Kind::Past(_)));
        let at = line
            .toks
            .iter()
            .position(|t| matches!(t.kind, Kind::Clock(_)));
        let (Some(at), false) = (at, served) else {
            return true;
        };
        // "It is 10:40 and you are standing on the pier at Skerry."
        let from = (0..at)
            .rev()
            .find(|i| line.toks.get(*i).is_some_and(|t| t.stop))
            .map_or(0, |i| i + 1);
        let opening = line.text(from) == "it" && line.text(from + 1) == "is";
        let to = (at..line.toks.len())
            .find(|i| line.toks.get(*i).is_some_and(|t| t.stop))
            .map_or(line.toks.len(), |i| i + 1);
        let to = if opening { to } else { at };
        // "... leave at 05:45": a timetable told in two sentences.
        let service = (from..to).any(|i| {
            matches!(
                line.text(i),
                "leave"
                    | "leaves"
                    | "depart"
                    | "departs"
                    | "sail"
                    | "sails"
                    | "run"
                    | "runs"
                    | "go"
                    | "goes"
                    | "departing"
                    | "leaving"
            )
        });
        if service && !line.has_any(&["you", "i", "he", "she", "we", "they", "if"]) {
            return true;
        }
        (from..to).all(|i| {
            let Some(tok) = line.toks.get(i).filter(|t| t.word()) else {
                return true;
            };
            let halt = HALTS.contains(&tok.text.as_str());
            let before_halt = HALTS.contains(&line.text(i + 1))
                || (tok.word()
                    && HALTS.contains(&line.text(i + 2))
                    && !READY.contains(&line.text(i + 1)));
            // "Zed is at the pier": a name may open the sentence.
            tok.cap && tok.text != "bus"
                || halt
                || before_halt
                || READY.contains(&tok.text.as_str())
        })
    })
}

/// Whether the place the question wants to reach comes right after "the
/// earliest", with nothing left out on the way.
fn arriving(toks: &[Tok]) -> bool {
    let own = [
        "earliest", "early", "soonest", "soon", "possible", "arrival", "arrive", "arrives",
        "reach", "get", "be", "turn", "up", "into",
    ];
    toks.iter().all(|t| {
        let w = t.text.as_str();
        t.cap
            || !t.word()
            || own.contains(&w)
            || ASKING.contains(&w)
            || HALTS.contains(&w)
            || w == "how"
            || READY.contains(&w)
    })
}

/// Whether the page holds nothing that turns the reading of a family round.
pub(super) fn sound(page: &Page, task: &str, family: usize) -> bool {
    if !layout(task, page.form) {
        return false;
    }
    let texts: Vec<String> = page.lines.iter().map(|l| written(&l.toks)).collect();
    if texts
        .iter()
        .any(|t| excepted(t) || (family != HOPS && bounded(t)) || (family == HOPS && early(t)))
    {
        return false;
    }
    for (line, text) in page.lines.iter().zip(&texts) {
        let timed = line.spans() > 0 && !text.starts_with("<span> the ");
        let turned = match family {
            TANK => joining(text) || (timed && pooled(text)),
            GANG => joining(text) || re!(r"\b(?:leaves|leave) @").is_match(text),
            TRIP => foreign(page, line, text) || re!(r"<span>(?: later)? by\b").is_match(text),
            SLIP => {
                let drifts = line.has_any(&[
                    "gains", "gain", "gaining", "loses", "lose", "losing", "fast", "slow",
                ]);
                joining(text) || (drifts && skewed(text)) || (!line.asks && mended(text))
            }
            YEARLY => several_days(text),
            DESK => ranged(text) || unsettled(text) || handed_in(page, line),
            RAILS => !line.asks && (halting(text) || joining(text)),
            _ => {
                re!(r"\b(?:each way|both ways|one way|round trip|there and back)\b").is_match(text)
            }
        };
        if turned {
            return false;
        }
        if !line.asks {
            continue;
        }
        let toks = wanted(line);
        let asked = written(toks);
        if supposed(text) || (family != TRIP && doubled(&asked)) {
            return false;
        }
        let labelled = || toks.iter().any(|t| t.proper() && t.text != "i");
        let fits = match family {
            TANK => {
                let own = [
                    "full",
                    "become",
                    "fully",
                    "completely",
                    "becomes",
                    "filled",
                    "say",
                    "happen",
                    "says",
                ];
                about(page, toks, &own) && !labelled() && !asked.contains("full and")
            }
            GANG => {
                let own = [
                    "fully",
                    "completely",
                    "finished",
                    "done",
                    "complete",
                    "completed",
                    "finish",
                    "ready",
                    "over",
                ];
                let last = re!(r"\bthe last [a-z]+ (?:is |was |gets )?[a-z]+(?:ed|ne)\b");
                about(page, toks, &own) && !labelled() && !re!(r"\b(?:he|she)\b").is_match(&asked)
                    || last.is_match(&asked) && !asked.contains("break")
            }
            TRIP => landing(&asked) || landing(text) && !asked.contains(" when "),
            YEARLY => yearly_target(page, line),
            DESK => {
                let own = [
                    "ready",
                    "due",
                    "back",
                    "collection",
                    "must",
                    "returned",
                    "weekday",
                ];
                let counted = re!(r"(?:<ord>|<num>|\b[a-z]+(?:teen|ty|en|ve|ur|ne|ht|ee|wo)) (?:[a-z]+ ){0,2}days?\b")
                    .is_match(&asked);
                counted || about(page, toks, &own) && !asked.contains("weekday")
            }
            RAILS => meeting(page, toks),
            HOPS => arriving(toks),
            _ => true,
        };
        if !fits {
            return false;
        }
    }
    match family {
        GANG => !repeated(page),
        DESK => !dashed(task),
        HOPS => ready(page),
        _ => true,
    }
}
