//! The lockout rules read by role: the length of the run, the word for a
//! failure, the window and how its edge is said, and the reply form.

use super::lockout::{Edge, Rules};
use super::read::Page;
use super::roles::{
    closing_words, echo_header, echoes, goal_talk, idioms, layout_talk, REPLY_NOISE, TURNS,
};
use super::{count, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "time", "offline", "caused", "tap", "answer", "sent", "dialled", "call", "payment",
    "suspended", "frozen", "freeze", "quarantined", "flagged", "isolated", "isolate", "stopped",
    "stop", "closed", "close", "revoked", "revoke", "barred", "disabled", "block", "triggered",
    "shut", "try", "tries", "request", "username", "timestamp", "id", "swipe", "scan",
    "blocked", "locked", "reading", "host", "card", "check", "transaction", "attempt", "login",
    "sign-in", "result", "outcome", "status", "account", "user", "badge", "code", "pin", "pass",
    "access", "security", "entries", "lock", "lockout", "suspension",
];

/// Words that would tie one account's run to another's, or measure the
/// window from one attempt to the next.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "other", "others", "another", "together", "combined", "across", "shared", "pooled",
    "neighbouring", "neighboring", "adjacent", "preceding", "previous", "next", "unlock",
    "unlocked", "expire", "expires", "cooldown",
];

/// Words of the rule itself, around the run and the window.
#[rustfmt::skip]
const RULE_NOISE: &[&str] = &[
    "sent", "span", "place", "took", "condition", "more", "one", "there", "given", "separate",
    "lie", "fall", "long", "stops", "spot", "out", "when", "whenever", "if", "provided", "once",
    "first", "last", "oldest", "newest", "earliest", "latest", "earlier", "later", "older",
    "newer", "most", "recent", "before", "after", "within", "inside", "between", "apart",
    "must", "where", "both", "same", "previous", "were", "had", "cancelled", "canceled", "void",
    "voided", "each", "all", "every", "should", "always", "single", "count", "counts",
    "counted", "that", "these", "those",
];

/// Words around the result that is not a failure.
#[rustfmt::skip]
const BREAK_NOISE: &[&str] = &[
    "if", "starts", "needs", "new", "from", "ok", "breaks", "refusals", "failures", "try",
    "too", "also", "well", "still", "again", "nothing", "any", "other", "one", "like", "same",
    "zero", "fresh", "itself", "after", "latest", "recent", "most", "last", "when", "whenever",
    "once", "where", "string", "row", "all", "each", "every", "but", "however", "though",
    "although", "both", "case", "count", "counts", "counted",
];

/// Words of a sentence that keeps each account's attempts to itself.
#[rustfmt::skip]
const APART_NOISE: &[&str] = &[
    "evaluated", "treated", "judged", "anyone", "else", "effect", "bearing", "taken", "account",
    "accounts", "affect", "difference", "independent", "tracked", "considered", "obviously",
    "influence", "nothing", "only", "other", "others", "another", "any", "count", "counts",
    "same", "own", "don't", "doesn't", "aren't", "isn't", "without", "must", "should", "when",
    "where", "whatever", "ignore", "ignored", "each", "every", "all", "happen", "if",
    "different", "however", "but",
];

/// Words of a sentence that lists what a log line holds.
#[rustfmt::skip]
const LAYOUT_NOISE: &[&str] = &[
    "whether", "either", "both", "then", "three", "last", "first", "second", "third", "finally",
    "after", "one", "when",
];

#[rustfmt::skip]
const QUESTION_NOISE: &[&str] = &[
    "sent", "out", "it", "that", "happen", "happened", "got", "gets", "triggered", "this",
    "first", "when", "where", "must", "should", "exactly", "cancelled", "canceled", "voided",
];

/// A window measured from each attempt to the one before it.
macro_rules! stepwise {
    () => {
        r"(?i)\b(?:the one before|of the previous|the previous (?:one|attempt|try|entry|swipe|failure)|preceding|neighbou?ring|adjacent|one (?:and|to) the next|to the next|since the (?:last|previous)|between (?:consecutive|successive|each)|each [a-z ]{0,20}apart)\b"
    };
}

/// Marks a result word wherever it stands, alone or in the plural.
fn take_result(page: &mut Page, word: &str) -> Vec<usize> {
    let mut places = Vec::new();
    for at in 0..page.len() {
        let text = page.text(at);
        for (start, _) in text.match_indices(word) {
            let bytes = text.as_bytes();
            let mut end = start + word.len();
            if bytes.get(end).is_some_and(|b| *b == b's') {
                end += 1;
            }
            let edge = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
            let before = start.checked_sub(1).and_then(|i| bytes.get(i));
            if edge(before) && edge(bytes.get(end)) {
                page.mark(at, start, end);
                places.push(at);
            }
        }
    }
    places.dedup();
    places
}

/// How the words before and after an amount of time bound the window.
fn edge(before: &str, after: &str) -> Option<(Edge, usize)> {
    let before = before.to_ascii_lowercase();
    let before = before.trim_end();
    let ends = |list: &[&str]| {
        list.iter()
            .find(|phrase| {
                before.strip_suffix(**phrase).is_some_and(|rest| {
                    rest.is_empty() || rest.ends_with(|c: char| !c.is_ascii_alphanumeric())
                })
            })
            .map(|phrase| phrase.len())
    };
    let after = after.to_ascii_lowercase();
    if after.starts_with(" or more") || after.starts_with(" or longer") {
        return None;
    }
    if after.starts_with(" or less") || after.starts_with(" or fewer") {
        return Some((Edge::Counts, 0));
    }
    if let Some(len) = ends(&[
        "no more than",
        "not more than",
        "at most",
        "no longer than",
        "not longer than",
        "up to",
        "a maximum of",
        "not exceeding",
        "no later than",
        "at the most",
    ]) {
        return Some((Edge::Counts, len));
    }
    if let Some(len) = ends(&["less than", "under", "fewer than", "shorter than", "below"]) {
        return Some((Edge::Excluded, len));
    }
    if ends(&[
        "more than",
        "at least",
        "over",
        "longer than",
        "exceeds",
        "exceeding",
        "beyond",
        "after",
        "later than",
    ])
    .is_some()
    {
        return None;
    }
    Some((Edge::Unclear, 0))
}

pub(super) fn read_rules<'a>(
    doc: &Doc<'a>,
    results: &[&'a str],
    accounts: &[&str],
) -> Option<Rules<'a>> {
    let statements = doc.statements();
    let names = accounts.iter().map(|a| a.to_ascii_lowercase()).collect();
    let mut page = Page::new(&statements, names, RISK);
    page.knows(SUBJECT.iter().copied());
    // The run: so many attempts back, or so many in a row.
    let run_hit = page
        .take_if(
            re!(concat!(
                r"(?i)\b",
                num!(),
                r" (?:most recent|latest|last|newest|previous|consecutive|straight|successive|back-to-back)\b"
            )),
            |_| true,
        )
        .or_else(|| {
            page.take_if(
                re!(concat!(
                    r"(?i)\b(?:most recent|latest|last|newest|previous) ",
                    num!(),
                    r"\b"
                )),
                |_| true,
            )
        })
        .or_else(|| {
            page.take_if(
                re!(concat!(
                    r"(?i)\b",
                    num!(),
                    r" (?:[A-Za-z_]+ ){1,3}(?:in a row|in succession|running|back to back|consecutively|on the trot)\b"
                )),
                |_| true,
            )
        })?;
    let run = usize::try_from(count(run_hit.get(1)?)?).ok()?;
    if !(2..=20).contains(&run) {
        return None;
    }
    let rule_text = page.text(run_hit.at);
    let said: Vec<&'a str> = results
        .iter()
        .copied()
        .filter(|word| {
            super::roles::holds_phrase(rule_text, word) || rule_text.contains(&format!("{word}s "))
        })
        .collect();
    let [fail] = said.as_slice() else {
        return None;
    };
    let mut rule_places = vec![run_hit.at];
    // The window, wherever it is said, and how its edge is put.
    let mut window: Option<(i64, Edge)> = None;
    let mut verge: Option<(i64, bool)> = None;
    let amounts = page.all(re!(concat!(
        r"(?i)\b",
        num!(),
        r"[ -](second|minute|hour)s?\b"
    )));
    for hit in amounts {
        let scale = match hit.get(2)?.to_ascii_lowercase().as_str() {
            "second" => 1,
            "minute" => 60,
            _ => 3600,
        };
        let span = count(hit.get(1)?)?.checked_mul(scale)?;
        // "Exactly 2 minutes still counts" settles the edge.
        let whole = page.text(hit.at);
        let sole = whole.get(..hit.start())?.to_ascii_lowercase();
        if sole.ends_with("exactly ") {
            let after = whole.get(hit.end()..)?;
            let said = re!(r"(?i)^(?: apart)? (?:(?:still |also |is still |is also )?(?:counts?|is (?:fine|ok|okay|allowed|enough|included)|included|qualifies)|((?:does not|doesn't|is not|isn't)(?: count| enough| included)))\b").captures(after)?;
            verge = Some((span, said.get(1).is_none()));
            page.mark(
                hit.at,
                sole.len() - "exactly ".len(),
                hit.end() + said.get(0)?.end(),
            );
            continue;
        }
        let text = page.text(hit.at);
        let (found, len) = edge(text.get(..hit.start())?, text.get(hit.end()..)?)?;
        let lead = text.get(..hit.start())?.trim_end().len();
        page.mark(hit.at, lead.saturating_sub(len), hit.start());
        page.all_in(
            hit.at,
            re!(r"(?i)^ or (?:less|fewer)\b| or (?:less|fewer)\b"),
        );
        window = match window {
            None => Some((span, found)),
            Some((known, _)) if known != span => return None,
            Some((_, Edge::Unclear)) => Some((span, found)),
            Some((_, known)) if found != Edge::Unclear && found != known => return None,
            known => known,
        };
        if !rule_places.contains(&hit.at) {
            rule_places.push(hit.at);
        }
    }
    if let Some((at_edge, counts)) = verge {
        let (span, known) = window?;
        if at_edge != span {
            return None;
        }
        let said = if counts { Edge::Counts } else { Edge::Excluded };
        if known != Edge::Unclear && known != said {
            return None;
        }
        window = Some((span, said));
    }
    let ordinal = [
        "", "", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ]
    .get(run)
    .copied()
    .unwrap_or("");
    for at in &rule_places {
        if re!(stepwise!()).is_match(page.text(*at)) {
            return None;
        }
        // The run may be counted again: "the first of the three".
        for hit in page.find(re!(concat!(r"(?i)\b", num!(), r"\b"))) {
            // "3 keypads" is another count that happens to be the same.
            let other = re!(r"^ ([a-z]+s)\b").captures(page.text(*at).get(hit.end()..)?).and_then(|c| c.get(1)).is_some_and(|m| {
                !re!(r"^(?:was|is|has|less|happens|falls|comes|attempts|tries|entries|results|swipes|failures|refusals|logins|sign-ins|lines|events|presses|scans|uses|times|goes|rejections|readings|knocks|answers|taps|records|rows)$").is_match(m.as_str())
            });
            if !other && hit.at == *at && hit.get(1).and_then(count) == i64::try_from(run).ok() {
                page.mark(hit.at, hit.start(), hit.end());
            }
        }
        page.all_in(*at, re!(r"(?i)\bof (?:each other|one another)\b"));
        page.excuse(*at, RULE_NOISE);
        if !ordinal.is_empty() {
            page.excuse(*at, &[ordinal]);
        }
    }
    echoes(&mut page);
    // The other result is an attempt like any other and ends a run.
    take_result(&mut page, fail);
    for other in results.iter().filter(|word| *word != fail) {
        let places = take_result(&mut page, other);
        // A result the rules never speak of could mean anything.
        if places.is_empty() {
            return None;
        }
        for at in places {
            let breaks = page.all_in(at, re!(
                r"(?i)\b(?:breaks?|interrupts?|interrupted|resets?|ends?|ended|restarts?|starts? (?:again|afresh|over|anew|from)|begins? again|clears?|stops?|cuts?|wipes?|broken|(?:is|are|being)(?: also| still| itself)? (?:an?|one of the) [a-z]+|counts?(?: as well| too)? as an? [a-z]+|(?:is|are)(?: also)? counted)\b"
            ));
            let listed = page.text(at).contains(&format!("{other} or {fail}"))
                || page.text(at).contains(&format!("{fail} or {other}"))
                || page.text(at).contains(&format!("{other} and {fail}"))
                || page.text(at).contains(&format!("{fail} and {other}"))
                || page.text(at).contains(&format!("{other}/{fail}"))
                || page.text(at).contains(&format!("{fail}/{other}"));
            if breaks.is_empty() && !listed {
                return None;
            }
            if !breaks.is_empty() {
                // "It then needs four new ones": the length of the run again.
                for hit in page.find(re!(concat!(r"(?i)\b", num!(), r"\b"))) {
                    if hit.at == at && hit.get(1).and_then(count) == i64::try_from(run).ok() {
                        page.mark(hit.at, hit.start(), hit.end());
                    }
                }
                page.excuse(at, BREAK_NOISE);
            }
            if listed {
                page.excuse(at, LAYOUT_NOISE);
            }
        }
    }
    // A result no line shows cannot change anything: "an OK ends a run".
    for hit in page.find(re!(
        r"^An? ([A-Z][A-Z_]+) (?:[a-z]+ )?is an? [a-z]+(?: too| as well)?,? (?:so|and|which) "
    )) {
        if hit.get(1).is_some_and(|word| !results.contains(&word)) {
            page.all_in(
                hit.at,
                re!(r"(?i)^an? [a-z_]+\b|\b(?:breaks?|ends?|interrupts?|resets?)\b"),
            );
            page.excuse(hit.at, BREAK_NOISE);
        }
    }
    // Each account's attempts are judged apart from the others'.
    let apart = page.find(re!(
        r"(?i)(?:\b(?:is|are) (?:separate|independent)\b|(?:\bno|\bnot|\b[a-z]+n't|\bnever|\bnothing|\bwithout|\birrelevant|\bregardless)\b[^.;]*\b(?:other|another|others)|\b(?:other|another|others)\b[^.;]*(?:\bno|\bnot|\b[a-z]+n't|\bnever|\bnothing|\birrelevant|\bignored|\bdisregarded|\bseparate|\bseparately)|\b(?:on|by) (?:its|their|his|her) own|\bown [a-z]+ (?:only|alone)|\bseparately|\bindependently|\bindependent of)\b"
    ));
    // "Users affect one another" would join the runs up.
    let kept: Vec<usize> = apart.iter().map(|hit| hit.at).collect();
    if page
        .places(re!(r"(?i)\b(?:one another|each other|other|others|another)\b"))
        .iter()
        .any(|at| {
            !kept.contains(at)
                && !rule_places.contains(at)
                && !results.iter().any(|word| page.text(*at).contains(word))
                && re!(r"(?i)\b(?:affects?|influences?|counts?|adds?|shares?|joins?|matters?|resets?|breaks?|ends?)\b").is_match(page.text(*at))
        })
    {
        return None;
    }
    for hit in apart {
        if rule_places.contains(&hit.at) {
            return None;
        }
        // Only the words that part them are read, not what lies between.
        page.all_in(hit.at, re!(
            r"(?i)\b(?:others?|another|own|separate|separately|independent|independently|irrelevant|regardless|disregarded|ignored|affect|influence)\b(?:'s)?"
        ));
        page.excuse(hit.at, APART_NOISE);
        page.denials_in(hit.at, re!(
            r"(?i)\b(?:have|has|makes?) no (?:effect|influence|difference|bearing|impact)\b|\b(?:do|does|did) not (?:affect|influence|matter|interrupt|reset)\b|\bnever (?:an? )?(?:affects?|influences?|resets?)\b|\bnot taken into account\b|\bnot affect (?:another|others?)\b"
        ));
    }
    // The reply: who and when in a stated order, or only who.
    let who_first = page.take_if(
        re!(r"\b([a-z]+(?:-[a-z]+)?)( |, | - | at | @ |,|\|| \| |/)HH:MM(:SS)?\b"),
        |hit| {
            !re!(r"^(?:as|in|at|like|format|form|time|times|the|is|are|with|be|using|reply|answer|style|a|an|of|and|then|by|written|pattern|to)$")
                .is_match(hit.get(1).unwrap_or("as"))
        },
    );
    let form = match who_first {
        Some(hit) => Some((hit.at, hit.get(2)?, hit.has(3), true, hit.end())),
        None => page
            .take(re!(
                r"\bHH:MM(:SS)?( |, | - |,|\|| \| |/)([a-z]+(?:-[a-z]+)?)\b"
            ))
            .map(|hit| {
                (
                    hit.at,
                    hit.get(2).unwrap_or(" "),
                    hit.has(1),
                    false,
                    hit.end(),
                )
            }),
    };
    let apart = |word: &str| {
        re!(r"^(?:and|with|only|for|where|nothing|no|or|so|please|format|form|in|without|but|on)$")
            .is_match(word)
    };
    let (joiner, seconds, reply): (&'a str, _, _) = match form {
        Some((at, joiner, seconds, named, end)) => {
            // A word on the other side as well leaves the order open.
            let text = page.text(at);
            let next = re!(r"^(?: |, | - |,|/|\|)([a-z]+)").captures(text.get(end..)?);
            let word = if named {
                next.and_then(|c| c.get(1)).map(|m| m.as_str())
            } else {
                None
            };
            if word.is_some_and(|w| !apart(w))
                || (!named
                    && re!(r"HH:MM(?::SS)?[^a-z]+([a-z]+)")
                        .captures(text)
                        .and_then(|c| c.get(1))
                        .is_some_and(|m| apart(m.as_str())))
            {
                return None;
            }
            page.excuse(at, REPLY_NOISE);
            page.excuse(at, QUESTION_NOISE);
            (
                joiner,
                Some(seconds),
                if named {
                    vec![true, false]
                } else {
                    vec![false, true]
                },
            )
        }
        None => {
            // Nothing but the name: no word of the time anywhere it is asked.
            let hit = page.take(re!(
                r"(?i)\b(?:only|just|nothing but) (?:the |that |its |their )?(?:name of the )?[a-z]+(?:'s)?(?: (?:name|id|code|login|number|label))?$|\b(?:the |that )?[a-z]+(?: (?:name|id|code|login|number|label))? (?:only|alone|and nothing else)$"
            ))?;
            let asks = |at: usize| {
                re!(r"(?i)\b(?:time|when|json|array|object|sentence)\b").is_match(page.text(at))
            };
            if asks(hit.at)
                || !re!(r"(?i)\b(?:reply|answer|respond|give|return|output|write|send|state)\b")
                    .is_match(page.text(hit.at))
            {
                return None;
            }
            let timed = (0..page.len()).any(|at| {
                re!(r"(?i)\b(?:at (?:what|which) time|and when|when did|the time (?:of|at|it))\b").is_match(page.text(at))
            });
            if timed {
                return None;
            }
            page.excuse(hit.at, REPLY_NOISE);
            ("", None, vec![true])
        }
    };
    // The question is about the first account shut out.
    let mut first = false;
    for at in page.places(re!(r"(?i)\bfirst\b")) {
        if !rule_places.contains(&at) {
            // "Which name comes first?" asks for something else.
            let shut = re!(
                r"(?i)\b(?:lock(?:ed|out)?|shut|suspended|frozen|froze|blocked|closed|stopped|isolated|flagged|disabled|barred|revoked|quarantined|banned|sent out|taken offline|triggered)\b|\b(?:be|is|was|gets?|got) (?:[a-z]+ )?[a-z]+ed\b"
            );
            let told = re!(
                r"(?i)\b(?:be|is|was|gets?|got) (?:listed|named|typed|written|shown|recorded|entered)\b"
            );
            if !shut.is_match(page.text(at)) || told.is_match(page.text(at)) {
                continue;
            }
            first = true;
            if re!(r"(?i)\b(?:which|whose|who|what)\b|^(?:(?:goal|please|now|then|so|check [a-z -]+ and):? )*(?:find|name|state|report|identify|determine|required)\b").is_match(page.text(at)) {
                page.serve(at);
            }
            page.excuse(at, QUESTION_NOISE);
        }
    }
    page.excuse_phrases(re!(
        r"(?i)\bthree (?:fields|columns|parts|items|things|values)\b"
    ));
    page.excuse_phrases(re!(r"\b[a-z_]+(?:[,|;][a-z_]+){2}\b"));
    closing_words(&mut page);
    goal_talk(
        &mut page,
        re!(r"(?i)\b(?:which|whose|who|find|check|report|know)\b.*\bfirst\b"),
    );
    page.excuse_phrases(re!(
        r"\b(?:PIN|VPN|ID)s?\b|(?i:^and (?:at (?:what|which) time|when)$)|(?i:\btime of (?:a|the) call\b)"
    ));
    page.excuse_phrases(re!(
        r"(?i)\bfrom (?:the )?(?:earliest|oldest) to (?:the )?(?:latest|newest)$|\bin (?:chronological|time|date) order\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)^(?:the )?(?:lines|rows|attempts|entries|records) are (?:listed |given |already )?in (?:time|chronological|date) order$|\balready (?:in (?:time )?order|sorted by time)\b|\b(?:come|came|comes) back\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\bwrites one (?:record|line) per [a-z]+ in the form\b"
    ));
    idioms(&mut page);
    echo_header(&mut page, doc);
    layout_talk(&mut page);
    for at in 0..page.len() {
        page.excuse(at, TURNS);
    }
    (first && page.rest_is_idle()).then_some(Rules {
        run,
        fail,
        window,
        reply,
        joiner,
        seconds,
    })
}
