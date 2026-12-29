//! The rules of a lockout as the prose gives them: who is shut out, after
//! which run of failures, inside which window, and how to reply.

use super::read::{record_words, Hit, Page};
use super::vocab_log::lockout::{APART_WORDS, BREAK_WORDS, RESULT_WORDS, TIME_WORDS, WINDOW_WORDS};
use super::{count, Doc, ASKING, LAYOUT_WORDS};

/// How the edge of the time window is treated.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Edge {
    Counts,
    Excluded,
    /// The wording fits both, so both must give the same answer.
    Unclear,
}

pub(super) struct Rules<'a> {
    pub(super) run: usize,
    pub(super) fail: &'a str,
    /// Longest gap in seconds between the first and last of a run.
    pub(super) window: Option<(i64, Edge)>,
    pub(super) wants_time: bool,
    /// Reply pieces in order: true for the account, false for the time.
    pub(super) reply: Vec<bool>,
    pub(super) joiner: &'a str,
    /// Whether the reply shows seconds, when it shows a time.
    pub(super) seconds: Option<bool>,
}

/// The length of a window in seconds.
fn span(hit: &Hit, amount: usize, unit: usize) -> Option<i64> {
    let scale = match hit.get(unit)?.to_ascii_lowercase().as_str() {
        "second" => 1,
        "minute" => 60,
        _ => 3600,
    };
    hit.get(amount)?.parse::<i64>().ok()?.checked_mul(scale)
}

/// Who is shut out and the words that lead into the run of failures.
macro_rules! head {
    () => {
        r"(?i)\b(?:an?|the|any|each|every) ([a-z]+) (?:becomes|gets|is|will be|goes|ends up) ([a-z]+)(?: out)? (?:at the moment|at the instant|the moment|the instant|as soon as|when|once|whenever|if|after|the first time|at the point when|right when) (?:(?:its|their|the|his|her|it has|there are) )?"
    };
}

/// The same as an order: the verb first, then who is shut out.
macro_rules! head_order {
    () => {
        r"(?i)\b(lock|block|freeze|suspend|revoke|disable|bar|ban|shut|flag|deactivate|close|stop|hold)(?: out)? (?:an?|the|any|each|every) ([a-z]+)(?: out)? (?:at the moment|at the instant|the moment|the instant|as soon as|when|once|whenever|if|after|the first time|at the point when|right when) (?:(?:its|their|the|his|her|it has|there are|that [a-z]+'s|the [a-z]+'s) )?"
    };
}

/// "... attempts are all" up to the result word, kept in its own case.
macro_rules! all_were {
    () => {
        r"(?: [a-z]+)? (?:are|were|have|is|had|all)(?: all| each)?(?: been| come back| read| show| ended in)? (?-i:([A-Z][A-Z_]+))\b"
    };
}

/// The words that may join the window to the run.
macro_rules! glue {
    () => {
        r"(?i),? ?(?:(?:and|provided|provided that|as long as|so long as|if|when|where|with|while) )?"
    };
}

/// Whether two forms of a verb, such as "lock" and "locked", are one verb.
fn same_verb(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    let past = |stem: &str, form: &str| {
        let doubled = stem.chars().last().map(|last| format!("{stem}{last}ed"));
        form == format!("{stem}ed")
            || form == format!("{stem}d")
            || doubled.as_deref() == Some(form)
            || (stem == "freeze" && form == "frozen")
            || (stem == "shut" && form == "shut")
            || (stem == "hold" && form == "held")
    };
    a == b || past(&a, &b) || past(&b, &a)
}

pub(super) fn read_rules<'a>(
    doc: &Doc<'a>,
    time_at: usize,
    results: &[&'a str],
) -> Option<Rules<'a>> {
    let sentences = doc.sentences();
    let mut page = Page::new(&sentences, record_words(&doc.rows), &[]);
    // The rule: who is shut out, after how many failures of which kind.
    let rule = page
        .take(re!(concat!(
            head!(),
            num!(),
            r" (?:most recent|latest|last|newest|previous)",
            all_were!()
        )))
        .or_else(|| {
            page.take(re!(concat!(
                head!(),
                r"(?:most recent|latest|last|newest|previous) ",
                num!(),
                all_were!()
            )))
        })
        .or_else(|| {
            page.take(re!(concat!(
                head!(),
                num!(),
                r" (?:consecutive|straight|successive|back-to-back) (?-i:([A-Z][A-Z_]+))s?(?: [a-z]+)?\b"
            )))
        })
        .or_else(|| {
            page.take(re!(concat!(
                head!(),
                num!(),
                r" (?-i:([A-Z][A-Z_]+))s?(?: [a-z]+)? (?:in a row|in succession|running|back to back|consecutively)\b"
            )))
        });
    // Given as an order, the verb and the noun change places.
    let (rule, ordered) = match rule {
        Some(rule) => (Some(rule), false),
        None => (
            page.take(re!(concat!(
                head_order!(),
                num!(),
                r" (?:most recent|latest|last|newest|previous)",
                all_were!()
            )))
            .or_else(|| {
                page.take(re!(concat!(
                    head_order!(),
                    r"(?:most recent|latest|last|newest|previous) ",
                    num!(),
                    all_were!()
                )))
            })
            .or_else(|| {
                page.take(re!(concat!(
                    head_order!(),
                    num!(),
                    r" (?:consecutive|straight|successive|back-to-back) (?-i:([A-Z][A-Z_]+))s?(?: [a-z]+)?\b"
                )))
            })
            .or_else(|| {
                page.take(re!(concat!(
                    head_order!(),
                    num!(),
                    r" (?-i:([A-Z][A-Z_]+))s?(?: [a-z]+)? (?:in a row|in succession|running|back to back|consecutively)\b"
                )))
            }),
            true,
        ),
    };
    let mut apart = None;
    let (noun, verb, fail, run) = match rule {
        Some(rule) => (
            rule.get(if ordered { 2 } else { 1 })?,
            rule.get(if ordered { 1 } else { 2 })?,
            rule.get(4)?,
            count(rule.get(3)?)?,
        ),
        None => {
            // Said the other way round: the run first, then what follows.
            let latest = page.take(re!(concat!(
                r"(?i)\b",
                num!(),
                r" (?:most recent|latest|last|newest|previous)",
                all_were!()
            )));
            let (at, size, fail) = match latest {
                Some(hit) => (hit.at, hit.get(1)?, hit.get(2)?),
                None => {
                    let run = page.take(re!(concat!(
                        r"(?i)\b",
                        num!(),
                        r" (?:(consecutive|straight|successive|back-to-back) )?(?-i:([A-Z][A-Z_]+))s?(?: [a-z]+)?( (?:in a row|in succession|running|back to back|consecutively|one after another))?"
                    )))?;
                    if !run.has(2) && !run.has(4) {
                        return None;
                    }
                    (run.at, run.get(1)?, run.get(3)?)
                }
            };
            let then = page.take_in(at, re!(r"(?i)(?:\b(?:gets?|has|have|sees?|makes?|leaves?|means?|and) |, )(?:that|the|this) ([a-z]+) (?:is |gets |becomes |will be )?([a-z]+)(?: out)?\b"))?;
            let noun = then.get(1)?;
            let same = page.take_in(at, re!(r"(?i)\b(?:for|on|by|from|with|against) (?:the same|one|a single|any one|a given|any) ([a-z]+)\b"));
            if same.is_some_and(|hit| {
                hit.get(1)
                    .is_none_or(|word| !word.eq_ignore_ascii_case(noun))
            }) {
                return None;
            }
            // Two attempts "apart" are the first and last of the run.
            apart = page.take_in(at, re!(r"(?i),? ?\b(?:(no more than|at most|not more than|up to|a maximum of|less than|under|fewer than|within) )(\d{1,5}) (minute|second|hour)s? apart\b,?"));
            (noun, then.get(2)?, fail, count(size)?)
        }
    };
    let run = usize::try_from(run).ok()?;
    if !(2..=10).contains(&run) || !results.contains(&fail) {
        return None;
    }
    // The window the run must fit in, stated on its first and last attempt
    // or on the run as a whole.
    let ends = page.take(re!(concat!(
        glue!(),
        r"the (?:oldest|earliest|first)(?: of (?:those|these|the|them)(?: ",
        num!(),
        r")?)?(?: [a-z]+)? (?:(?:happened|was|came|occurred|is|falls|fell|lies|took place|comes) )?",
        r"(?:(no more than|at most|not more than|up to|a maximum of|no longer than|less than|under|fewer than|within|inside) )?(\d{1,5}) (minute|second|hour)s?",
        r"( or less| or fewer| at most| at the most)? (?:before|of|earlier than|older than|ahead of|prior to|from|behind) the (?:newest|latest|last|most recent)(?: one| of them)?"
    )));
    let window = if let Some(hit) = ends {
        if let Some(again) = hit.get(1) {
            if usize::try_from(count(again)?).ok()? != run {
                return None;
            }
        }
        let before = hit.get(2).map(str::to_ascii_lowercase);
        let edge = match (before.as_deref(), hit.has(5)) {
            (Some("less than" | "under" | "fewer than"), false) => Edge::Excluded,
            (Some("within" | "inside"), false) => Edge::Unclear,
            (Some(_), false) | (None, true) => Edge::Counts,
            _ => return None,
        };
        Some((span(&hit, 3, 4)?, edge))
    } else if let Some(hit) = page.take(re!(concat!(
        glue!(),
        r"(?:(?:all )?(?:those|these|the|they|them)(?: ",
        num!(),
        r")?(?: [a-z]+)? (?:all )?(?:fall|falls|fell|happen|happened|occur|occurred|come|came|lie|are|were|sit|land|landed) )?",
        r"(?:all )?(within|inside|in) (?:a span of |a window of |a period of |the space of |the same |an? |any )?(\d{1,5})[- ](minute|second|hour)s?",
        r"(?: of each other| of one another| window| span| period)?"
    ))) {
        if let Some(again) = hit.get(1) {
            if usize::try_from(count(again)?).ok()? != run {
                return None;
            }
        }
        Some((span(&hit, 3, 4)?, Edge::Unclear))
    } else if let Some(hit) = page.take(re!(concat!(
        glue!(),
        r"(no more than|at most|not more than|up to|a maximum of|less than|under|fewer than) (\d{1,5}) (minute|second|hour)s? (?:separates?|lies? between|pass(?:es)? between|elapses? between|(?:is|are) between|between) the (?:oldest|earliest|first)(?: of (?:those|these|the|them)(?: ",
        num!(),
        r")?)?(?: one)? (?:from|and) the (?:newest|latest|last|most recent)(?: one| of them)?"
    ))) {
        if let Some(again) = hit.get(4) {
            if usize::try_from(count(again)?).ok()? != run {
                return None;
            }
        }
        let edge = match hit.get(1)?.to_ascii_lowercase().as_str() {
            "less than" | "under" | "fewer than" => Edge::Excluded,
            _ => Edge::Counts,
        };
        Some((span(&hit, 2, 3)?, edge))
    } else if let Some(hit) = page
        .find(re!(r"(?i)\b(?:(no more than|at most|not more than|up to|a maximum of|no longer than|less than|under|fewer than|within|inside) )?(\d{1,5})[- ](minute|second|hour)s?( or less| or fewer| at most| at the most)?"))
        .first()
        .filter(|_| apart.is_none())
    {
        // Said some other way: a time limit in a clause that names both
        // the first and the last attempt of the run can only bound the
        // time between those two.
        let echo = page.take_in(
            hit.at,
            re!(concat!(r"(?i)\b(?:of )?(?:the|those|these|all) ", num!(), r"\b")),
        );
        if let Some(again) = echo.as_ref().and_then(|e| e.get(1)) {
            if usize::try_from(count(again)?).ok()? != run {
                return None;
            }
        }
        let need = ["first|oldest|earliest", "last|newest|latest|recent"];
        if !page.bag_fits_after(hit, &need, WINDOW_WORDS) {
            return None;
        }
        let before = hit.get(1).map(str::to_ascii_lowercase);
        let edge = match (before.as_deref(), hit.has(4)) {
            (Some("less than" | "under" | "fewer than"), false) => Edge::Excluded,
            (Some("within" | "inside"), false) => Edge::Unclear,
            (Some(_), false) | (None, true) => Edge::Counts,
            _ => return None,
        };
        Some((span(hit, 2, 3)?, edge))
    } else if let Some(hit) = apart {
        if run != 2 {
            return None;
        }
        let edge = match hit.get(1)?.to_ascii_lowercase().as_str() {
            "less than" | "under" | "fewer than" => Edge::Excluded,
            "within" => Edge::Unclear,
            _ => Edge::Counts,
        };
        Some((span(&hit, 2, 3)?, edge))
    } else {
        None
    };
    // Other results are attempts too: saying so must say they end a run.
    // A result named in the rules that never occurs in the log is read
    // the same way.
    let token = re!(r"\b[A-Z][A-Z_]+s?\b");
    let is_fail = |word: &str| word == fail || word.strip_suffix('s') == Some(fail);
    let mut places: Vec<(usize, bool)> = Vec::new();
    for hit in page.find(token) {
        let word = hit.get(0)?;
        if !is_fail(word) && !places.iter().any(|p| p.0 == hit.at) {
            places.push((hit.at, results.contains(&word)));
        }
    }
    // Every other result in the log must be among those explained.
    let mut explained: Vec<&str> = Vec::new();
    for (at, logged) in places {
        let breaks =
            re!(r"(?i)\b(?:break|interrupt|reset|end|stop|restart|clear|cut|wipe|halt)s?\b");
        if !logged && !breaks.is_match(page.text(at)) {
            continue;
        }
        let named = page.all_in(at, token);
        let others = named
            .iter()
            .filter(|hit| hit.get(0).is_some_and(|word| !is_fail(word)))
            .count();
        if others != 1 {
            return None;
        }
        explained.extend(named.iter().filter_map(|hit| hit.get(0)));
        let need = ["break|interrupt|reset|end|stop|restart|clear|cut|wipe|halt"];
        if !page.bag_in(at, &need, BREAK_WORDS, &[noun], 3) {
            return None;
        }
    }
    if results.iter().any(|r| *r != fail && !explained.contains(r)) {
        return None;
    }
    // Attempts by other accounts leave an account's run alone.
    let apart = page
        .bag(
            &[
                "other|another|different",
                "no|not|never|don't|doesn't|nothing|unaffected",
            ],
            APART_WORDS,
            &[noun, verb],
            3,
        )
        .is_some();
    // Or each account is said to be judged by itself.
    if !apart {
        let alone = [
            "run",
            "streak",
            "sequence",
            "counted",
            "tracked",
            "kept",
            "judged",
            "count",
            "attempt",
            "considered",
            "looked",
            "handled",
            "treated",
            "followed",
        ];
        page.bag(
            &["own|separately|independently|itself|individually|independent|separate"],
            &alone,
            &[noun],
            1,
        );
    }
    // The line layout, when given, must agree with where the time sits.
    if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b(?:(?:each|every|one|a|an|the) )?",
        line!(),
        r"(?: per [a-z]+)?(?: is| reads| shows| gives| has| holds| lists| contains| records| carries| are| read| show| give)?:? (?:an? |the )?([a-z]+)(?:,| then|, then) (?:an? |the )?([a-z]+)(?:,|,? then|,? and then|,? and) (?:an? |the )?([a-z]+)\b"
    ))) {
        let mut clocks = 0;
        for group in 1..=3 {
            let word = hit.get(group)?.to_ascii_lowercase();
            if TIME_WORDS.contains(&word.as_str()) {
                clocks += 1;
                if group - 1 != time_at {
                    return None;
                }
            }
            if RESULT_WORDS.contains(&word.as_str()) && group - 1 == time_at {
                return None;
            }
        }
        if clocks != 1 {
            return None;
        }
    } else {
        // Said some other way, a layout sentence still only names fields.
        let fields = [LAYOUT_WORDS, TIME_WORDS, &RESULT_WORDS[..]].concat();
        page.bag(&["line|row|entry|record"], &fields, &[noun], 3);
    }
    // The question: the first one shut out, with or without the time.
    let asked = page
        .take(re!(r"(?i)\b(?:(?:which|what) ([a-z]+)|who) (?:is|gets|becomes|was|got|will be|ends up) (?:the first(?: one)? (?:to be|to get|that is|that gets) ([a-z]+)|([a-z]+)(?: out)? first)(,? and (?:at what time|when|at which time|what time|at what moment))?"))
        .or_else(|| {
            page.take(re!(r"(?i)\b(?:name|find|identify|give|report|state|determine) the first ([a-z]+) (?:to be|to get|that is|that gets|which is) ([a-z]+)()(?: out)?(,? (?:and|together with|along with) (?:the time|when|the moment|the timestamp)(?: (?:it|that|this) (?:happens|happened|occurs))?)?"))
        })?;
    let asked_verb = asked.get(2).filter(|v| !v.is_empty()).or(asked.get(3))?;
    // "Who" asks for whoever the rule is about.
    if asked
        .get(1)
        .is_some_and(|word| !word.eq_ignore_ascii_case(noun))
        || !same_verb(asked_verb, verb)
    {
        return None;
    }
    let wants_time = asked.has(4);
    // The reply form.
    // The reply may name the thing by its label: "username" for a user.
    let is_noun = |hit: &Hit, group: usize| {
        hit.get(group).is_some_and(|word| {
            let (word, noun) = (word.to_ascii_lowercase(), noun.to_ascii_lowercase());
            word.strip_prefix(noun.as_str()).is_some_and(|label| {
                [
                    "", "name", "id", "code", "number", "_name", "_id", "-name", "-id",
                ]
                .contains(&label)
            })
        })
    };
    // The reply pattern is read wherever it sits; the words around it
    // must be the usual ones for asking.
    let around = [ASKING, &["name", "id", "identifier", "alone", "time"]].concat();
    let shown = if let Some(hit) = page.take_if(
        re!(r"(?i)\b([a-z]+)( |, | at | - |: )(?-i:(HH:MM(?::SS)?))(?:$|[ ,])"),
        |hit| is_noun(hit, 1),
    ) {
        Some((hit.at, vec![true, false], hit.get(2)?, hit.get(3)?))
    } else {
        page.take_if(
            re!(r"(?i)\b(?-i:(HH:MM(?::SS)?))( |, | - |: )([a-z]+)\b"),
            |hit| is_noun(hit, 3),
        )
        .and_then(|hit| Some((hit.at, vec![false, true], hit.get(2)?, hit.get(1)?)))
    };
    let (reply, joiner, seconds) = match shown {
        Some((at, reply, joiner, clock)) => {
            if !page.bag_in(at, &[], &around, &[noun], 1) {
                return None;
            }
            (reply, joiner, Some(clock.len() == 8))
        }
        None => {
            let need = [
                "reply|answer|respond|give|return|output|write|report|state|name|written|given|returned",
                noun,
            ];
            let (_, plain) = around.split_last()?;
            page.bag(&need, plain, &[], 0)?;
            (vec![true], "", None)
        }
    };
    page.settled().then_some(Rules {
        run,
        fail,
        window,
        wants_time,
        reply,
        joiner,
        seconds,
    })
}
