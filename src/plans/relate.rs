//! The grammar of "this needs that": one clause that names tasks is read
//! into pairs of a task and a task it must wait for. A clause that names
//! tasks but is not understood word for word is refused, never guessed.
use super::page::words;
use std::ops::Range;

/// What a clause says about the order of tasks.
pub(super) enum Told {
    /// Pairs of a task and one it has to wait for, and the stretches of
    /// the clause that said so.
    Needs(Vec<(usize, usize)>, Vec<Range<usize>>),
    /// Tasks said to wait for nothing, and the stretch that said so.
    Free(Vec<usize>, Range<usize>),
    /// The clause is not about the order of tasks.
    Nothing,
}

struct Group {
    members: Vec<usize>,
    span: Range<usize>,
}

#[rustfmt::skip]
const FILLER: &[&str] = &[
    "task", "tasks", "job", "jobs", "step", "steps", "activity", "activities", "operation",
    "operations", "stage", "stages", "phase", "phases", "the", "both", "each", "all", "also",
    "of", "and", "similarly", "likewise", "finally", "lastly", "meanwhile", "while", "whereas",
    "but", "next", "too", "either", "item", "items", "chore", "chores",
];
#[rustfmt::skip]
const MODALS: &[&str] = &[
    "must", "has", "have", "had", "to", "can", "may", "should", "will", "is", "are", "be",
    "been", "only", "just", "right", "straight", "directly", "strictly", "it", "that", "get",
    "gets", "going", "under", "way", "underway", "scheduled", "come", "comes", "go", "goes",
    "happen", "happens", "run", "runs", "proceed", "proceeds", "a", "an", "as", "soon", "its",
    "their", "own", "does", "do", "you", "we", "which", "in", "turn", "being", "itself", "any",
    "work", "take", "takes",
];
#[rustfmt::skip]
const BACK: &[&str] = &[
    "need", "needs", "require", "requires", "await", "awaits", "depend", "depends", "rely",
    "relies", "hinge", "hinges", "wait", "waits", "follow", "follows", "after", "once", "when",
    "until", "till", "following", "upon", "behind", "awaiting", "waiting", "succeed", "succeeds",
];
#[rustfmt::skip]
const FORTH: &[&str] = &[
    "before", "precede", "precedes", "prior", "ahead", "then", "unlock", "unlocks", "enable",
    "enables", "lead", "leads",
];
const LINKS: &[&str] = &["on", "for", "by", "of"];
#[rustfmt::skip]
const STARTS: &[&str] = &[
    "start", "starts", "started", "starting", "begin", "begins", "begun", "beginning",
];
#[rustfmt::skip]
const ENDS: &[&str] = &[
    "finish", "finishes", "finished", "end", "ends", "ended", "complete", "completed",
    "completes", "done", "over", "completion", "ready", "through",
];
#[rustfmt::skip]
const AFTERWORDS: &[&str] = &[
    "first", "as", "well", "place", "out", "them", "completely", "fully", "entirely", "totally",
    "there", "with", "already", "beforehand", "in", "advance", "earlier",
];

/// Whether a word is part of this grammar and so no noun for a task.
pub(super) fn speaks(word: &str) -> bool {
    [FILLER, MODALS, BACK, FORTH, LINKS, STARTS, ENDS, AFTERWORDS]
        .iter()
        .any(|list| list.contains(&word))
        || negation(word)
        || word.ends_with("ed")
}

/// "painted", "edited": what is done to a task, whatever it is. Words that
/// say it is not done, or not all of it, are not among them.
fn plainly_done(word: &str) -> bool {
    #[rustfmt::skip]
    const ODD: [&str; 36] = [
        "skip", "omit", "cancel", "remov", "exclud", "drop", "delay", "paus", "interrupt", "stop",
        "split", "shar", "prevent", "need", "doubl", "tripl", "halv", "revers", "lengthen",
        "shorten", "extend", "reduc", "block", "chang", "swap", "repeat", "ignor", "postpon",
        "abandon", "add", "clos", "ban", "forbid", "limit", "waiv", "replac",
    ];
    word.len() > 4 && word.ends_with("ed") && !ODD.iter().any(|odd| word.starts_with(odd))
}

fn negation(word: &str) -> bool {
    ["cannot", "not", "never", "no"].contains(&word) || word.ends_with("n't")
}

/// The words of a stretch between names, without filler. "go ahead" is one
/// verb, and no "ahead of".
fn tokens(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut last = "";
    for (_, word) in words(text, 0) {
        let verb = word == "ahead" && last.starts_with("go");
        last = word;
        if !verb && !FILLER.contains(&word) {
            out.push(word);
        }
    }
    if text.contains("->") || text.contains("=>") {
        out.push("then");
    }
    if text.contains("<-") {
        out.push("after");
    }
    out
}

fn any(tokens: &[&str], list: &[&str]) -> bool {
    tokens.iter().any(|word| list.contains(word))
}

fn only(tokens: &[&str], lists: &[&[&str]]) -> bool {
    tokens.iter().all(|word| {
        lists.iter().any(|list| list.contains(word)) || negation(word) || plainly_done(word)
    })
}

/// Which way the words between two groups point: `Some(true)` when the
/// first group waits for the second.
fn direction(mid: &[&str], bare: Option<bool>) -> Option<bool> {
    let has = |word: &str| mid.contains(&word);
    if !only(
        mid,
        &[
            MODALS,
            BACK,
            FORTH,
            LINKS,
            STARTS,
            ENDS,
            &[
                "preceded",
                "followed",
                "needed",
                "required",
                "necessary",
                "essential",
                "prerequisite",
                "prerequisites",
            ],
        ],
    ) {
        return None;
    }
    let denied = mid.iter().any(|word| negation(word));
    let back = any(mid, BACK);
    let forth = any(mid, FORTH);
    if has("preceded") {
        return (has("by") && !denied && !forth).then_some(true);
    }
    if has("followed") {
        return (has("by") && !denied && !back).then_some(false);
    }
    if any(mid, &["needed", "required", "necessary", "essential"]) {
        // "is needed for", "is required before".
        return (!denied && !back && (any(mid, &["for", "by"]) || has("before"))).then_some(false);
    }
    if any(mid, &["prerequisite", "prerequisites"]) {
        return (!denied && !back && !forth).then_some(!any(mid, &["of", "for", "to"]));
    }
    if denied {
        // "cannot start before", "may not begin until": the first waits.
        let cue: Vec<&&str> = mid
            .iter()
            .filter(|word| BACK.contains(word) || FORTH.contains(word))
            .collect();
        return matches!(cue.as_slice(), [word] if ["before", "until", "till"].contains(word))
            .then_some(true);
    }
    match (back, forth) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        (false, false) if mid.is_empty() => bare,
        _ => None,
    }
}

/// One relation between exactly two groups, with the words around them.
/// Only the clause itself is read: up to a comma on either side.
fn pair(text: &str, first: &Group, second: &Group, bare: Option<bool>) -> Option<Told> {
    let lead = text.get(..first.span.start)?;
    let lead = lead
        .rfind(',')
        .map_or(lead, |at| lead.get(at + 1..).unwrap_or(""));
    let mid = text.get(first.span.end..second.span.start)?;
    let tail = text.get(second.span.end..)?;
    // A remark hung on in brackets or after a dash is not part of it.
    let tail = re!(r"[,;(]| - ")
        .find(tail)
        .map_or(tail, |cut| tail.get(..cut.start()).unwrap_or(""));
    let read = first.span.start - lead.len()..second.span.end + tail.len();
    let (lead, mut tail) = (tokens(lead), tokens(tail));
    if any(
        &tokens(mid),
        &["need", "needs", "require", "requires", "awaits", "wants"],
    ) {
        // "needs A done before it can start" only repeats itself.
        if let Some(at) = tail.iter().position(|word| *word == "before") {
            let rest = tail.split_off(at);
            if !only(&rest, &[&["before", "it", "this", "that"], MODALS, STARTS]) {
                return None;
            }
        }
    }
    if tail
        .iter()
        .any(|word| *word == "respectively" || negation(word))
        || !only(&tail, &[MODALS, STARTS, ENDS, AFTERWORDS])
    {
        return None;
    }
    let first_waits = if lead
        .iter()
        .all(|word| ["then", "note", "here", "that", "except", "so"].contains(word))
    {
        let mid = tokens(mid);
        let waits = direction(&mid, bare)?;
        // What waits is a start, and what it waits for is a finish.
        // "C is done after B" speaks of doing it, not of its end.
        let (in_mid, in_tail) = if waits {
            (ENDS, STARTS)
        } else {
            (STARTS, ENDS)
        };
        let mid: Vec<&str> = mid.into_iter().filter(|word| *word != "done").collect();
        if any(&mid, in_mid) || any(&tail, in_tail) {
            return None;
        }
        waits
    } else {
        // "After A is done, B can start"; "Before B can start, A must end".
        let opener: Vec<&str> = lead
            .iter()
            .copied()
            .filter(|word| !["then", "only", "just", "right", "as", "soon"].contains(word))
            .collect();
        let waits = match opener.as_slice() {
            [] if lead.contains(&"soon") => false,
            ["after"] | ["once"] | ["when"] | ["following"] => false,
            ["before"] | ["to", "start"] | ["to", "begin"] | ["prior", "to"] => true,
            _ => return None,
        };
        let (about_first, about_second) = mid.split_once(',').unwrap_or((mid, ""));
        // "Before C we must finish B": the verb is about the second.
        let (about_first, about_second) =
            match re!(r"^\s*(?:we|you|one|they) ").is_match(about_first) {
                true if about_second.is_empty() => ("", about_first),
                _ => (about_first, about_second),
            };
        let (about_first, about_second) = (tokens(about_first), tokens(about_second));
        let plain: &[&[&str]] = &[MODALS, STARTS, ENDS, &["then", "comes", "first"]];
        let denied = about_first
            .iter()
            .chain(&about_second)
            .any(|word| negation(word));
        if denied || !only(&about_first, plain) || !only(&about_second, plain) {
            return None;
        }
        let (of_first, of_second) = if waits {
            (ENDS, STARTS)
        } else {
            (STARTS, ENDS)
        };
        if any(&about_first, of_first) || any(&tail, of_second) || any(&about_second, of_second) {
            return None;
        }
        waits
    };
    let (waiting, needed) = if first_waits {
        (first, second)
    } else {
        (second, first)
    };
    let mut out = Vec::new();
    for task in &waiting.members {
        for other in &needed.members {
            if task == other {
                return None;
            }
            out.push((*task, *other));
        }
    }
    Some(Told::Needs(out, vec![read]))
}

fn groups(text: &str, found: &[(Range<usize>, usize)]) -> Vec<Group> {
    let joiner = re!([concat!(
        r"^(?:'s)?\s*(?:,|and|&|, and|plus|, plus|as well as)?\s*(?:both |also )?(?:tasks? |jobs? ",
        r"|steps? |activit(?:y|ies) |operations? )?$",
    ),]);
    let mut out: Vec<Group> = Vec::new();
    for (span, task) in found {
        match out.last_mut() {
            Some(last) if joiner.is_match(text.get(last.span.end..span.start).unwrap_or("#")) => {
                last.members.push(*task);
                last.span.end = span.end;
            }
            _ => out.push(Group {
                members: vec![*task],
                span: span.clone(),
            }),
        }
    }
    out
}

/// Reads one clause. `found` holds the task names in it, in order, with
/// their place in `text`; `bare` says which way a list without any verb
/// points, when a heading has settled that.
pub(super) fn told(
    text: &str,
    found: &[(Range<usize>, usize)],
    bare: Option<bool>,
) -> Option<Told> {
    let all = groups(text, found);
    // "Any of C and D", "once either of them is done": one may be enough.
    let loose = re!(
        r"\b(?:any|either|one|some|most|a few|two|half)(?: one)? of\b|\b(?:either|whichever|at least|at most)\b"
    );
    if !all.is_empty()
        && loose
            .find_iter(text)
            .any(|cue| all.iter().any(|group| group.span.start >= cue.end()))
        && all.len() > 1
    {
        return None;
    }
    match all.as_slice() {
        [] => Some(Told::Nothing),
        [group] => {
            let free = re!([concat!(
                r"\b(?:no (?:prerequisites?|dependenc(?:y|ies)|predecessors?|requirements?|preconditions?",
                r"|conditions?)|nothing|none|right away|straight ?away|immediately|at once|at any ?time|any",
                r" ?time|from the (?:start|outset|beginning)|at the (?:start|outset|beginning|very start)|at",
                r" time zero|independent(?:ly)?|unconstrained|freely|on (?:the first day|day (?:zero|one))|no",
                r" other(?: [a-z]+)?|(?:don't|doesn't|do not|does not) (?:depend|rely|wait|need|require",
                r"|hinge)\w*(?: on| for)? (?:anything|any (?:other )?(?:task|job|step)s?|any others?",
                r"|others))\b",
            ),]);
            // Only the clause around the names, up to a comma either way.
            let before = text.get(..group.span.start)?;
            let before = before
                .rfind(',')
                .map_or(before, |at| before.get(at + 1..).unwrap_or(""));
            let after = text.get(group.span.end..)?;
            let after = after
                .find(',')
                .map_or(after, |at| after.get(..at).unwrap_or(""));
            let rest = format!("{before} {after}");
            if !free.is_match(&rest) {
                return Some(Told::Nothing);
            }
            // "E may not start at once" says the opposite.
            if words(&free.replace_all(&rest, " "), 0)
                .into_iter()
                .any(|(_, word)| negation(word))
            {
                return None;
            }
            // The rest of the clause may only say that, in plain words.
            let beyond = free.replace_all(&rest, " ");
            let plain = !beyond.contains("each other")
                && words(&beyond, 0).into_iter().all(|(_, word)| {
                    FILLER.contains(&word)
                        || MODALS.contains(&word)
                        || STARTS.contains(&word)
                        || BACK.contains(&word)
                        || LINKS.contains(&word)
                        || free.is_match(word)
                        || negation(word)
                        || [
                            "no",
                            "any",
                            "at",
                            "from",
                            "prerequisite",
                            "prerequisites",
                            "dependencies",
                            "dependency",
                            "predecessors",
                            "predecessor",
                            "requirements",
                            "preconditions",
                            "conditions",
                            "anything",
                            "else",
                            "whatsoever",
                            "s",
                            "others",
                            "other",
                            "the",
                        ]
                        .contains(&word)
                });
            let read = group.span.start - before.len()..group.span.end + after.len();
            Some(if plain {
                Told::Free(group.members.clone(), read)
            } else {
                Told::Nothing
            })
        }
        [first, second] => pair(text, first, second, bare),
        many => {
            // "A -> B -> C" and "A, then B, then C": each waits for the last.
            let chain = many.windows(2).all(|two| {
                let (Some(a), Some(b)) = (two.first(), two.get(1)) else {
                    return false;
                };
                tokens(text.get(a.span.end..b.span.start).unwrap_or("#")) == ["then"]
            });
            let outer = tokens(text.get(..many.first()?.span.start)?).is_empty()
                && tokens(text.get(many.last()?.span.end..)?).is_empty();
            if chain && outer {
                let mut out = Vec::new();
                for two in many.windows(2) {
                    for task in &two.get(1)?.members {
                        for other in &two.first()?.members {
                            out.push((*task, *other));
                        }
                    }
                }
                let all = 0..text.len();
                return Some(Told::Needs(out, vec![all]));
            }
            // Several relations in a row: the last one starts after the
            // last comma or "and" that leaves it whole.
            let mut cuts: Vec<(usize, usize)> = text
                .match_indices(',')
                .map(|(at, _)| (at, at + 1))
                .collect();
            cuts.extend(text.match_indices(" and ").map(|(at, _)| (at, at + 5)));
            cuts.sort_unstable();
            for (end, start) in cuts.into_iter().rev() {
                let inside = |span: &Range<usize>| span.start < start && span.end > end;
                if found.iter().any(|(span, _)| inside(span)) {
                    continue;
                }
                let right: Vec<(Range<usize>, usize)> = found
                    .iter()
                    .filter(|(span, _)| span.start >= start)
                    .map(|(span, task)| (span.start - start..span.end - start, *task))
                    .collect();
                let left: Vec<(Range<usize>, usize)> = found
                    .iter()
                    .filter(|(span, _)| span.end <= end)
                    .cloned()
                    .collect();
                let right_text = text.get(start..)?;
                if groups(right_text, &right).len() != 2 || left.is_empty() {
                    continue;
                }
                let (Some(Told::Needs(mut last, read)), Some(Told::Needs(mut rest, mut spans))) = (
                    told(right_text, &right, bare),
                    told(text.get(..end)?, &left, bare),
                ) else {
                    continue;
                };
                rest.append(&mut last);
                spans.extend(
                    read.into_iter()
                        .map(|span| span.start + start..span.end + start),
                );
                return Some(Told::Needs(rest, spans));
            }
            // "A before C, A before D": a relation to each comma.
            let mut out = Vec::new();
            let mut spans = Vec::new();
            let mut start = 0;
            for end in text
                .match_indices(',')
                .map(|(at, _)| at)
                .chain([text.len()])
            {
                let piece = start..end;
                let held: Vec<(Range<usize>, usize)> = found
                    .iter()
                    .filter(|(span, _)| piece.start <= span.start && span.end <= piece.end)
                    .map(|(span, task)| (span.start - piece.start..span.end - piece.start, *task))
                    .collect();
                let piece = text.get(piece)?;
                if held.len() == found.len() || groups(piece, &held).len() != 2 {
                    return None;
                }
                let Some(Told::Needs(pairs, read)) = told(piece, &held, bare) else {
                    return None;
                };
                out.extend(pairs);
                spans.extend(
                    read.into_iter()
                        .map(|span| span.start + start..span.end + start),
                );
                start = end + 1;
            }
            Some(Told::Needs(out, spans))
        }
    }
}
