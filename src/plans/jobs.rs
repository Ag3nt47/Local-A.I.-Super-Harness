//! Tasks with lengths and prerequisites read from any layout: the shortest
//! time for the whole plan with free hands or a few shared workers, and
//! how far one task may overrun without lengthening it.
use super::asked::{wants, Asks, LEAD, LEAST, UNITS};
use super::packs::lists;
use super::page::{
    is_plain_letter, measured, no_name, one_unit, order_keys, sound, words, Form, Page, Rules,
};
use super::relate::{self, told, Told};
use super::timetable::{earliest, longest_after, shared};
use std::ops::Range;

const MAX_TASKS: usize = 20;

/// Words that stand before a number without naming a task.
#[rustfmt::skip]
const NOT_NAMES: &[&str] = &[
    "only", "just", "all", "the", "in", "with", "about", "after", "within", "under", "over",
    "exactly", "least", "most", "than", "for", "of", "by", "at", "to", "takes", "take", "has",
    "have", "uses", "needs", "need", "are", "is", "be", "and", "or", "question", "part", "total",
    "each", "every", "any", "some", "both", "either", "from", "on", "there", "we", "i", "you",
    "they", "it", "this", "that", "these", "those", "minimum", "maximum", "task", "job", "step",
    "activity", "operation", "stage", "phase", "tasks", "jobs", "steps", "activities",
    "operations", "stages", "phases", "last", "lasts", "day", "week", "hour", "minute", "days",
    "weeks", "hours", "minutes", "answer", "then", "so", "but", "if", "as", "up", "another",
    "other", "first", "next", "crew", "team", "staff", "workforce", "limit", "capacity",
    "resources", "deadline", "duration", "durations", "length", "lengths", "note", "requires",
    "require", "following", "around", "roughly", "nearly", "between", "during", "until", "before",
];

/// A lone capital letter is a name even where the word is not.
fn not_a_name(word: &str) -> bool {
    let letter = word.len() == 1 && word.bytes().all(|b| b.is_ascii_uppercase());
    let low = word.to_ascii_lowercase();
    !letter && (NOT_NAMES.contains(&low.as_str()) || WORKERS.contains(&low.as_str()))
}

struct Tasks {
    names: Vec<String>,
    lengths: Vec<u64>,
    /// Where each task is stated on its own: what follows its length.
    rows: Vec<Range<usize>>,
    /// Where the first task is stated.
    from: usize,
}

/// A task as stated: the whole phrase, its name, its length, and how the
/// two are joined, with the unit.
struct Item {
    all: Range<usize>,
    name: Range<usize>,
    length: u64,
    shape: String,
}

fn items(page: &Page) -> Vec<Item> {
    let item = re!(
        r"\b([A-Z]\d{1,2}|[A-Za-z]+)\b(\s*[:=(|,/-]\s*\(?|\s+(?:takes|lasts|needs|requires|is|runs for|at|for)\s+|\s+\(?)(\d{1,3})\b(?:\s?(days?|hours?|weeks?|minutes?|months?|seconds?|hrs?|mins?|wks?|h|d|w|s)\b)?\)?"
    );
    item.captures_iter(page.raw())
        .filter_map(|found| {
            let name = found.get(1)?;
            if not_a_name(name.as_str()) {
                return None;
            }
            let join: String = found.get(2)?.as_str().split_whitespace().collect();
            let unit = found
                .get(4)
                .map_or("", |unit| unit.as_str().trim_end_matches('s'));
            Some(Item {
                all: found.get(0)?.range(),
                name: name.range(),
                length: found.get(3)?.as_str().parse().ok()?,
                shape: format!("{join} {unit}"),
            })
        })
        .collect()
}

/// Tasks stated one after another: "A 4, B 6, C 3" or "A: 4 days; B: 6
/// days". The longest such run is taken.
fn in_a_run(page: &Page) -> Vec<Item> {
    let gap = re!(
        r"^\s*(?:[,;|]|, and|and|\.)?\s*(?:(?:task|job|step|activity|operation|stage|phase)\s+)?$"
    );
    let mut best: Vec<Item> = Vec::new();
    let mut run: Vec<Item> = Vec::new();
    for item in items(page) {
        let joined = run.last().is_some_and(|last| {
            gap.is_match(page.raw().get(last.all.end..item.all.start).unwrap_or("#"))
        });
        if !joined && run.len() > best.len() {
            best = std::mem::take(&mut run);
        } else if !joined {
            run.clear();
        }
        run.push(item);
    }
    if run.len() > best.len() {
        best = run;
    }
    best
}

/// Tasks stated each with more said about it: "wiring (4): strip", "glaze:
/// 6 days, after footing", "B takes 6 days and needs A". All must agree on
/// what joins name and length.
fn in_rows(page: &Page) -> Vec<Item> {
    let mut by_shape: Vec<Vec<Item>> = Vec::new();
    for item in items(page) {
        // "works 8 hours" names no task; bare pairs need a letter for name.
        // "Add 5" at the head of a sentence is an order.
        let lettered = page
            .original(item.name.clone())
            .bytes()
            .all(|b| !b.is_ascii_lowercase());
        if item.shape.starts_with(' ') && !(lettered && item.name.len() <= 3) {
            continue;
        }
        match by_shape
            .iter_mut()
            .find(|rows| rows.first().is_some_and(|first| first.shape == item.shape))
        {
            Some(rows) => rows.push(item),
            None => by_shape.push(vec![item]),
        }
    }
    by_shape
        .into_iter()
        .max_by_key(Vec::len)
        .unwrap_or_default()
}

/// "jobs A to H last 2, 6, 3 ... hours respectively": names in a range
/// or a list, and the lengths in the same order.
fn in_order(page: &mut Page) -> Option<Tasks> {
    let found = lists(page, 3);
    let [list] = found.as_slice() else {
        return None;
    };
    let sentence = page.sentence(list.span.start);
    let cue =
        re!(r"\b(?:respectively|in that order|in this order|in the same order|in order|in turn)\b");
    let said = cue.find(page.seen_in(sentence.clone()))?;
    let said = sentence.start + said.start()..sentence.start + said.end();
    let lengths = list.values.clone();
    let range = re!(r"\b([A-Z])(?: to | through | - |-| up to )([A-Z])\b");
    let series =
        re!(r"\b[A-Za-z][A-Za-z0-9]*(?:, [A-Za-z][A-Za-z0-9]*)+,? and [A-Za-z][A-Za-z0-9]*\b");
    let (names, at) = if let Some(found) = range.captures(page.raw()) {
        let (first, last) = (
            found.get(1)?.as_str().bytes().next()?,
            found.get(2)?.as_str().bytes().next()?,
        );
        let names: Vec<String> = (first..=last)
            .map(|letter| char::from(letter).to_string())
            .collect();
        (names, found.get(0)?.range())
    } else {
        let split = |text: &str| -> Vec<String> {
            words(text, 0)
                .into_iter()
                .filter(|(_, word)| *word != "and")
                .map(|(_, word)| word.to_string())
                .collect()
        };
        let mut found = series
            .find_iter(page.raw())
            .map(|m| (split(m.as_str()), m.range()))
            .filter(|(names, _)| names.len() == lengths.len());
        let only = found.next()?;
        if found.next().is_some() {
            return None;
        }
        only
    };
    if names.len() != lengths.len() {
        return None;
    }
    page.cross(list.span.clone());
    page.cross(said);
    page.cross(at.clone());
    // A few lengths may be restated by name; they must agree.
    let again = re!(
        r"\b([A-Z])(?: is| at| takes| lasts| =|:)? (\d{1,3})\b(?:\s*(?:days?|hours?|weeks?|minutes?|months?|hrs?|mins?))?"
    );
    let mut spans = Vec::new();
    for found in again.captures_iter(page.raw()) {
        let (all, name, length) = (found.get(0)?, found.get(1)?, found.get(2)?);
        if !page.standing(all.range()) {
            continue;
        }
        let task = names.iter().position(|known| known == name.as_str())?;
        if lengths.get(task).copied() != length.as_str().parse().ok() {
            return None;
        }
        spans.push(all.range());
    }
    for span in spans {
        page.cross(span);
    }
    Some(Tasks {
        names,
        lengths,
        rows: Vec::new(),
        from: at.start.min(list.span.start),
    })
}

fn tasks(page: &mut Page) -> Option<Tasks> {
    let run = in_a_run(page);
    let rows = in_rows(page);
    let by_rows = rows.len() > run.len();
    let stated = if by_rows { rows } else { run };
    let out = if stated.len() >= 3 {
        let mut out = Tasks {
            names: stated
                .iter()
                .map(|item| page.original(item.name.clone()).to_string())
                .collect(),
            lengths: stated.iter().map(|item| item.length).collect(),
            rows: Vec::new(),
            from: stated.first()?.all.start,
        };
        // "strip empty (3)" among "wiring (4)" and "plaster (3)": a word more
        // before one name than before the others leaves that name in doubt.
        let odd = |item: &Item| {
            let before = page.raw().get(..item.all.start).unwrap_or("");
            let from = before
                .rfind(['\n', ';', ':', ',', '|', '.', '(', ')', '/'])
                .map_or(0, |at| at + 1);
            words(before.get(from..).unwrap_or(""), 0).last().is_some_and(|(_, word)| {
                !re!(r"^(?i:the|and|then|also|tasks?|jobs?|steps?|activit(?:y|ies)|operations?|stages?|phases?)$").is_match(word)
            })
        };
        let odds = stated.iter().skip(1).filter(|item| odd(item)).count();
        let single = |item: &Item| {
            let before = page.raw().get(..item.all.start).unwrap_or("").trim_end();
            let last = words(before, 0)
                .last()
                .map(|(at, word)| (at + word.len(), word.to_string()));
            last.is_some_and(|(end, word)| {
                end == before.len()
                    && word.len() == 1
                    && word.bytes().all(|b| b.is_ascii_uppercase())
            })
        };
        let opens = |item: &Item| {
            let before = page
                .raw()
                .get(..item.all.start)
                .unwrap_or("")
                .trim_end_matches([' ', '|']);
            before.is_empty() || before.ends_with('\n')
        };
        let ragged = stated.iter().skip(1).all(opens) && !stated.first().is_some_and(opens);
        if ragged
            || (odds > 0 && 2 * odds < stated.len())
            || stated
                .first()
                .is_some_and(|first| odds == 0 && single(first))
        {
            return None;
        }
        if by_rows {
            // With a line to each task the rest of the line is about it.
            let lined = stated.iter().all(|item| {
                let before = page
                    .raw()
                    .get(..item.all.start)
                    .unwrap_or("")
                    .trim_end_matches([' ', '|']);
                before.is_empty() || before.ends_with('\n')
            });
            for (index, item) in stated.iter().enumerate() {
                let rest = page.raw().get(item.all.end..).unwrap_or("");
                let end = if lined {
                    item.all.end + rest.find('\n').unwrap_or(rest.len())
                } else {
                    page.sentence(item.all.end).end
                };
                let next = stated
                    .get(index + 1)
                    .map_or(end, |next| next.all.start.min(end));
                out.rows.push(item.all.end..next.max(item.all.end));
                page.cross(item.all.clone());
            }
        } else {
            page.cross(out.from..stated.last()?.all.end);
        }
        out
    } else {
        in_order(page)?
    };
    // "labelled A to H", "tasks A, B and C": the names once more.
    let roll = re!(
        r"\b([A-Z]) (?:to|through|-) ([A-Z])\b|\b[A-Za-z][A-Za-z0-9]*(?:, [A-Za-z][A-Za-z0-9]*)+,? and [A-Za-z][A-Za-z0-9]*\b"
    );
    let raw = page.raw().to_string();
    for found in roll.captures_iter(&raw) {
        let all = found.get(0)?;
        let listed = words(all.as_str(), 0);
        let same = match (found.get(1), found.get(2)) {
            (Some(first), Some(last)) => {
                out.names.first().is_some_and(|name| name == first.as_str())
                    && out.names.last().is_some_and(|name| name == last.as_str())
                    && last
                        .as_str()
                        .bytes()
                        .next()?
                        .checked_sub(first.as_str().bytes().next()?)
                        == u8::try_from(out.names.len() - 1).ok()
            }
            _ => {
                let named = listed.iter().filter(|(_, word)| *word != "and");
                named.clone().count() == out.names.len()
                    && named.zip(&out.names).all(|((_, word), name)| word == name)
            }
        };
        if same && page.standing(all.range()) {
            page.cross(all.range());
        }
    }
    let distinct = out.names.iter().enumerate().all(|(at, name)| {
        !out.names
            .iter()
            .skip(at + 1)
            .any(|other| other.eq_ignore_ascii_case(name))
    });
    let sized = out.lengths.iter().all(|length| *length >= 1);
    if out.names.iter().any(|name| name.len() > 1 && no_name(name)) {
        return None;
    }
    // "There is a break at 3" among the tasks A to H is not one of them.
    let lettered = out
        .names
        .iter()
        .filter(|name| !name.bytes().any(|b| b.is_ascii_lowercase()))
        .count();
    if lettered > 0 && lettered < out.names.len() {
        return None;
    }
    ((3..=MAX_TASKS).contains(&out.names.len()) && distinct && sized).then_some(out)
}

/// Every task name still standing in a stretch of the page.
fn mentions(page: &Page, span: Range<usize>, names: &[String]) -> Vec<(Range<usize>, usize)> {
    let all = words(page.seen_in(span.clone()), span.start);
    let mut out = Vec::new();
    for (at, word) in &all {
        let bare = word.strip_suffix("'s").unwrap_or(word);
        let here = *at..*at + bare.len();
        let spelt = page.original(here.clone());
        let Some(task) = names
            .iter()
            .position(|name| name == spelt || (name.len() > 1 && name.eq_ignore_ascii_case(spelt)))
        else {
            continue;
        };
        if !page.standing(here.clone()) || (spelt.len() == 1 && is_plain_letter(page, *at, names)) {
            continue;
        }
        out.push((here, task));
    }
    out
}

/// Which way a bare list of names after a task points, by the heading
/// over the rows: `Some(true)` when they are what the task waits for.
fn heading(intro: &str) -> Option<bool> {
    let forth = re!([concat!(
        r"\b(?:successors?|followed by|unlocks?|enables?|dependents?|blocks?|releases?|leads? to",
        r"|comes? next|after it|depend on it|wait(?:s|ing)? (?:for|on) it|needs? it|requires? it",
        r"|follows? it)\b",
    ),]);
    let back = re!([concat!(
        r"\b(?:prerequisites?|predecessors?|precedence|must (?:already )?be [a-z]+ (?:first|before\w*)",
        r"|[a-z]+ed (?:first|beforehand)|depends? on|needs?|requires?|before it|finished first|done",
        r" first|must (?:already )?be (?:finished|done|complete)|waits? (?:for|on)|comes? after|must",
        r" follow|preceded by|relies on)\b",
    ),]);
    let without = forth.replace_all(intro, " ");
    match (back.is_match(&without), forth.is_match(intro)) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// Whether a list under a heading of predecessors opens with "before": one
/// of the two is then not as it should be.
fn contrary(text: &str, bare: Option<bool>) -> bool {
    bare == Some(true) && re!(r":[^a-z@]*(?:before|precedes|then|unlocks|enables)\b").is_match(text)
        || bare == Some(false) && re!(r":[^a-z@]*(?:after|needs|requires|awaits)\b").is_match(text)
}

/// What the tasks are called: "rooms" where there are "six rooms to be
/// painted", and whatever word keeps standing before their names.
fn kinds(page: &Page, names: &[String]) -> Vec<String> {
    let all = words(page.seen(), 0);
    let mut out: Vec<String> = Vec::new();
    let mut add = |word: &str| {
        let one = word.strip_suffix('s').unwrap_or(word);
        for word in [one.to_string(), format!("{one}s"), word.to_string()] {
            if !out.contains(&word) {
                out.push(word);
            }
        }
    };
    for (_, value, after) in page.counts() {
        if value != names.len() || measured(&after) {
            continue;
        }
        if let Some(noun) = after
            .iter()
            .find(|word| word.len() > 3 && word.ends_with('s') && !relate::speaks(word))
        {
            add(noun);
        }
    }
    let mut before: Vec<(&str, usize)> = Vec::new();
    for (index, (at, word)) in all.iter().enumerate() {
        let spelt = page.original(*at..*at + word.len());
        if spelt.len() == 1 && names.iter().any(|name| name == spelt) {
            if let Some((_, lead)) = index.checked_sub(1).and_then(|at| all.get(at)) {
                match before.iter_mut().find(|(known, _)| known == lead) {
                    Some((_, times)) => *times += 1,
                    None => before.push((lead, 1)),
                }
            }
        }
    }
    for (lead, times) in before {
        if times >= 3 && lead.len() > 2 && !relate::speaks(lead) && super::count(lead).is_none() {
            add(lead);
        }
    }
    out
}

/// Reads every statement of order on the page into a set of needed tasks
/// for each task. `None` when one names tasks and cannot be read.
fn order(page: &mut Page, tasks: &Tasks, kinds: &[String]) -> Option<Vec<u32>> {
    let names = &tasks.names;
    let mut needs = vec![0u32; names.len()];
    let mut free: Vec<usize> = Vec::new();
    // The nouns for the tasks say nothing about their order.
    let plain = |text: &str| -> String {
        let mut out = text.to_string();
        for (at, word) in words(text, 0) {
            if kinds.iter().any(|kind| kind == word) {
                out.replace_range(at..at + word.len(), &" ".repeat(word.len()));
            }
        }
        out
    };
    let mut note = |told: Told, base: usize, page: &mut Page| -> Option<()> {
        match told {
            Told::Needs(pairs, spans) => {
                for (task, other) in pairs {
                    *needs.get_mut(task)? |= 1u32.checked_shl(u32::try_from(other).ok()?)?;
                }
                for span in spans {
                    page.cross(base + span.start..base + span.end);
                }
            }
            Told::Free(members, span) => {
                free.extend(members);
                page.cross(base + span.start..base + span.end);
            }
            Told::Nothing => {}
        }
        Some(())
    };
    let mut bare = heading(page.seen_in(0..tasks.from));
    for (task, rest) in tasks.rows.iter().enumerate() {
        // The row's own task stands in front as the one that waits.
        let text = format!("@ : {}", plain(page.seen_in(rest.clone())));
        let mut found = vec![(0..1, task)];
        found.extend(
            mentions(page, rest.clone(), names)
                .into_iter()
                .map(|(span, task)| (span.start - rest.start + 4..span.end - rest.start + 4, task)),
        );
        if contrary(&text, bare) {
            return None;
        }
        let said = told(&text, &found, bare)?;
        if matches!(said, Told::Nothing) && found.len() > 1 {
            return None;
        }
        // Offsets in the made-up text lie four past those in the row.
        let shift = |span: Range<usize>| span.start.saturating_sub(4)..span.end.saturating_sub(4);
        let said = match said {
            Told::Needs(pairs, spans) => Told::Needs(pairs, spans.into_iter().map(shift).collect()),
            Told::Free(members, span) => Told::Free(members, shift(span)),
            Told::Nothing => Told::Nothing,
        };
        note(said, rest.start, page)?;
    }
    bare = None;
    for (sentence, _) in page.sentences() {
        // What stands before a colon or a dash introduces; the statements
        // follow. "D: A, B" is one statement under a heading.
        let mut start = sentence.start;
        let text = page.seen_in(sentence.clone()).to_string();
        let cuts = re!(r":| - ")
            .find_iter(&text)
            .map(|m| (sentence.start + m.start(), sentence.start + m.end()));
        let mut pieces = Vec::new();
        for (end, next) in cuts.chain([(sentence.end, sentence.end)]) {
            let piece = start..end;
            let held = mentions(page, piece.clone(), names);
            let alone = matches!(held.as_slice(), [(span, _)]
                if words(plain(page.seen_in(piece.clone())).as_str(), piece.start).iter().all(|(at, _)| span.contains(at)));
            if alone && end < sentence.end {
                // The name belongs with what follows the mark.
                continue;
            }
            if held.is_empty() {
                bare = heading(page.seen_in(piece.clone())).or(bare);
            }
            pieces.push(piece);
            start = next;
        }
        for piece in pieces {
            let found: Vec<(Range<usize>, usize)> = mentions(page, piece.clone(), names)
                .into_iter()
                .map(|(span, task)| (span.start - piece.start..span.end - piece.start, task))
                .collect();
            if found.is_empty() {
                continue;
            }
            let text = plain(page.seen_in(piece.clone()));
            if contrary(&text, bare) {
                return None;
            }
            let said = told(&text, &found, bare)?;
            note(said, piece.start, page)?;
        }
    }
    free.iter()
        .all(|task| needs.get(*task) == Some(&0))
        .then_some(needs)
}

/// People or machines that do the tasks.
#[rustfmt::skip]
pub(super) const WORKERS: &[&str] = &[
    "workers", "people", "persons", "fitters", "technicians", "cooks", "machinists", "builders",
    "staff", "hands", "engineers", "mechanics", "painters", "volunteers", "employees", "men",
    "women", "machines", "robots", "printers", "crews", "teams", "helpers", "operators",
    "labourers", "laborers", "electricians", "plumbers", "carpenters", "nurses", "chefs",
    "bakers", "students", "developers", "programmers", "testers", "assistants", "interns",
    "apprentices", "contractors", "decorators", "joiners", "roofers", "clerks", "editors",
    "analysts", "researchers", "gardeners", "cleaners", "tailors", "welders", "packers",
    "drivers", "porters", "servers", "processors", "cores", "stations", "lines", "friends",
    "colleagues", "elves", "members", "specialists", "agents", "artists", "writers", "kids",
    "children", "siblings", "sisters", "brothers", "partners", "mates", "lads",
];

/// The number of shared workers, if one is stated. Its word is crossed out.
fn workers(page: &mut Page, kinds: &[String], tasks: usize) -> Option<Option<usize>> {
    let seen = page.seen().to_string();
    let mut found: Vec<(usize, usize, Vec<String>)> = page.counts();
    for pair in re!(r"\bpair of ([a-z]+)\b").captures_iter(&seen) {
        let (Some(all), Some(noun)) = (pair.get(0), pair.get(1)) else {
            continue;
        };
        found.push((all.start(), 2, vec![noun.as_str().to_string()]));
    }
    // Nouns used for a single one of their kind: "either painter".
    let again: Vec<&str> =
        re!(r"\b(?:(?:either|neither|each|every|any|no|one|same|single|a|an) )+([a-z]+)\b")
            .captures_iter(&seen)
            .filter_map(|found| found.get(1).map(|noun| noun.as_str()))
            .collect();
    let mut stated: Option<usize> = None;
    for (at, value, after) in found {
        let us = after.first().is_some_and(|next| next == "of")
            && after
                .get(1)
                .is_some_and(|next| next == "us" || next == "them");
        const WORK: [&str; 18] = [
            "task",
            "tasks",
            "job",
            "jobs",
            "step",
            "steps",
            "activity",
            "activities",
            "operation",
            "operations",
            "stage",
            "stages",
            "phase",
            "phases",
            "chore",
            "chores",
            "item",
            "items",
        ];
        let theirs = |noun: &String| {
            WORK.contains(&noun.as_str())
                || kinds.contains(noun)
                || re!(r"^(?:days|hours|weeks|minutes|months|seconds)$").is_match(noun)
        };
        // Hands to spare are not a number of workers.
        if re!(r"\bfree $").is_match(seen.get(..at).unwrap_or(""))
            || after.iter().take(3).any(|next| next == "hands")
        {
            continue;
        }
        // The noun may stand after an adjective or two: "identical benches".
        let agent = after.iter().take_while(|noun| !theirs(noun)).any(|noun| {
            if WORKERS.contains(&noun.as_str()) {
                return true;
            }
            // A noun used again for the one that does a task is a worker.
            let Some(one) = noun.strip_suffix('s').filter(|one| one.len() > 2) else {
                return false;
            };
            let short = one.strip_suffix('e').unwrap_or(one);
            again.contains(&one) || again.contains(&short)
        });
        if !(us || agent) || value == tasks && value > 4 {
            continue;
        }
        // "Each task is done by two workers" says what a task takes.
        let lead = seen.get(page.sentence(at).start..at).unwrap_or("");
        let shared = value > 1
            && re!(r"\b(?:by|with|needs?|requires?|takes?|occupies|occupy|ties up|uses?|for)(?: (?:exactly|just|only|both|the|at least))*\s*$")
            .is_match(lead)
            && re!(r"\b(?:each|every|any|an?|no|one|all)(?: [a-z]+)? [a-z]+ (?:is|are|must|has|have|can|may|needs?|requires?|takes?|occup\w+|ties|uses?)\b")
                .is_match(lead);
        if shared {
            return None;
        }
        if !(1..=4).contains(&value) || stated.is_some_and(|known| known != value) {
            return None;
        }
        stated = Some(value);
        page.cross_word(at);
    }
    // "All three can do every task": the workers again.
    if let Some(crew) = stated {
        for (at, value, after) in page.counts() {
            let lead = page.seen().get(..at).unwrap_or("");
            let can = after
                .first()
                .is_some_and(|next| next == "can" || next == "may");
            if value == crew && can && lead.trim_end().ends_with("all") {
                page.cross_word(at);
            }
        }
    }
    // "Only one worker is available": counts leave "one" alone.
    if stated.is_none() {
        let single = re!(r"\b(?:only|just) (?:one|a single) ([a-z]+)\b");
        if let Some(found) = single.captures(&seen) {
            if found.get(1).is_some_and(|noun| {
                WORKERS
                    .iter()
                    .any(|known| known.strip_suffix('s') == Some(noun.as_str()))
            }) {
                stated = Some(1);
            }
        }
    }
    Some(stated)
}

/// Whether a word of the pattern stands on the page without a "not"
/// before it in its clause. "no limit" and the like deny nothing.
fn allowed(page: &Page, pattern: &crate::harness::pattern::Regex) -> bool {
    let seen = page.seen();
    pattern.find_iter(seen).any(|found| {
        let from = page.sentence(found.start()).start;
        let before = seen.get(from..found.start()).unwrap_or("");
        let before = before
            .rfind([',', ':'])
            .map_or(before, |at| before.get(at..).unwrap_or(""));
        let before =
            re!(r"\b(?:no|not) (?:a )?(?:limit|shortage|restriction|cap|constraint|bound|lack)\b")
                .replace_all(before, " ");
        // "Tasks that do not depend on each other" are still allowed.
        let before = re!(r"\b(?:that|which) (?:do not|don't) (?:depend|rely|wait) (?:on|for)\b")
            .replace_all(&before, " ");
        !re!(r"\b(?:no|not|never|cannot|without|nobody|neither|nor)\b|n't\b").is_match(&before)
    })
}

/// The parts of a reply key that say which figure it names: a unit such
/// as "days" counts only when nothing else does.
fn bare_key(key: &str) -> String {
    let parts: Vec<&str> = key.split('_').collect();
    let unit = |part: &str| {
        [
            "days", "day", "weeks", "hours", "minutes", "months", "seconds", "max", "maximum",
            "time",
        ]
        .contains(&part.to_ascii_lowercase().as_str())
    };
    let kept: Vec<&str> = parts.iter().copied().filter(|part| !unit(part)).collect();
    if kept.is_empty() { parts } else { kept }.join("_")
}

/// Whether what is asked is the time until all is done, not the time of one
/// task or half of them.
fn of_the_whole(page: &Page, kinds: &[String]) -> bool {
    let whole = re!([concat!(
        r"\b(?:whole|entire|all|every\w*|complet\w*|finish\w*|done|takes?|ready|built|edited|over|makespan",
        r"|critical path|project|job|plan|pass)\b",
    ),]);
    let one = re!(r"\b(?:an?|any|one|each|per|average)(?: single)? ([a-z]+)\b");
    let asked = re!(r"\b(?:what|how|find|determine|calculate|compute|give|state)\b");
    let mut said = false;
    for (span, question) in page.sentences() {
        let text = page.seen_in(span);
        if !question && !asked.is_match(text) {
            continue;
        }
        said |= whole.is_match(text);
        let single = one.captures_iter(text).any(|found| {
            found.get(1).is_some_and(|noun| {
                let noun = noun.as_str();
                re!(r"^(?:task|job|step|activity|operation|stage|phase)$").is_match(noun)
                    || kinds.iter().any(|kind| kind == noun)
            })
        });
        if question && single {
            return false;
        }
    }
    said
}

const TIME: &str = r"(?:time|duration|length|span|makespan|completion time|finishing time|finish time|project (?:length|duration|time))";
const GIVE: &str = r"(?:slack|float|overrun|delay|leeway|margin|slippage|spare time)";

/// The ways of asking for the length of the whole plan and for the slack of
/// one task.
fn lengths<'a>() -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "{lead} {least}(?: possible| total| overall| project)*(?: {units})? (?:{time}|amount of time)\\b",
                "|{lead} {least}(?: possible)?(?: total)? number of (?P<noun>[a-z]+)\\b",
                "|{lead} {least}(?: possible)? {units}\\b",
                "|{lead} earliest(?: possible)?(?: time| {units}| moment| date)?\\b",
                "|{lead} (?:total |overall )?(?:length|duration)(?: in {units})? of the (?:critical path|project|plan|schedule|whole|entire)\\b",
                "|{lead} (?:makespan|critical path)\\b",
                "|^how (?:long|soon|quickly|fast) (?:does|do|will|would|is|can|could|must|at|before|until)\\b",
                "|^how (?:many|few) {units}(?: (?:does|do|will|would|is|are|can|could|must|at|pass|need|before|until|of {give}|longer|late|later|over|more))\\b",
                "|^by how many {units}\\b|^how much (?:longer|later|{give}|extra time|spare time)\\b",
                "|{lead} (?:(?:largest|greatest|maximum|most|longest|total|biggest)(?: possible)? )?(?:number of (?:extra |additional |spare )?{units}|{give})\\b",
            ),
            lead = LEAD,
            least = LEAST,
            units = UNITS,
            time = TIME,
            give = GIVE,
        )),
        tail: re!(&format!(
            concat!(
                r"^(?:all|every|everything|each|task|job|step|activity|complete\w*|finish\w*|done|build|built|run|runs|made|ready|until|till",
                r"|before|after|which|when|if|by|least|most|best|minimum|take|takes|taken|over|pass|together",
                r"|parallel|critical|path|project|length|duration|time|late|later|longer|long|than|stated|planned",
                r"|delay\w*|overr[ua]n\w*|slip\w*|absorb\w*|alone|itself|own|its|without|making|lengthen\w*|extend\w*",
                r"|prolong\w*|affect\w*|chang\w*|unchanged|any|bigger|beyond|extra|only|other|while|up|earliest|day|end|leave|answer|suppose|kept",
                r"|{least}|{units}|{give}|push\w*|mov\w*|total|not|no|start|starts|begin|begins|still)$",
            ),
            least = LEAST,
            units = UNITS,
            give = GIVE,
        )),
        best: re!(&format!(
            r"^(?:{TIME}|{GIVE}|{UNITS}|project|completion|finishing|finish|amount|number|path|time)$"
        )),
        counts: &|noun| re!(&format!("^{UNITS}$")).is_match(noun),
        done: true,
        says: re!(&format!(
            r"^(?:times?|durations?|lengths?|makespan|slack|overrun|delay|total|{UNITS})$"
        )),
    }
}

pub(super) fn plan(mut page: Page, form: Form) -> Option<String> {
    let tasks = tasks(&mut page)?;
    let kinds = kinds(&page, &tasks.names);
    let needs = order(&mut page, &tasks, &kinds)?;
    let crew = workers(&mut page, &kinds, tasks.names.len())?;
    let names = &tasks.names;
    let (start, finish) = earliest(&tasks.lengths, &needs)?;
    let whole = finish.iter().copied().max()?;
    // A name still standing is the one task a question is about.
    let left = mentions(&page, 0..page.seen().len(), names);
    let about = left.first().cloned();
    if left
        .iter()
        .any(|(_, task)| Some(*task) != about.as_ref().map(|(_, task)| *task))
    {
        return None;
    }
    for (at, value, after) in page.counts() {
        let answers = value == 2
            && matches!(form, Form::Keys(_))
            && after.first().is_some_and(|next| {
                [
                    "numbers",
                    "questions",
                    "answers",
                    "things",
                    "values",
                    "figures",
                    "quantities",
                    "results",
                    "parts",
                ]
                .contains(&next.as_str())
            });
        // "nobody does two tasks at once" only says one at a time.
        let lead = page.seen_in(page.sentence(at).start..at).to_string();
        let at_once = value == 2
            && re!(r"\b(?:no|not|never|cannot|nobody|neither)\b|n't\b").is_match(&lead)
            && after
                .iter()
                .any(|word| ["at", "once", "simultaneously", "together"].contains(&word.as_str()));
        // "the two technicians are identical" names the crew again.
        let again = crew == Some(value) && lead.trim_end().ends_with("the");
        if (value == names.len() && !measured(&after)) || answers || at_once || again {
            page.cross_word(at);
        }
    }
    page.drop_labels();
    page.eat(re!([
        r"\b(?:unbroken|one|single|uninterrupted) stretch\b",
        r"\bequally (?:skilled|qualified|able|capable|good|fast|quick|experienced)\b|\bto spare\b",
        r"\b(?:time|day|hour|minute|week|month) (?:zero|0|one|1)\b",
    ]));
    page.own(re!(
        r"\b(?:all(?: the)?|any|no|some|for|until|when|before|after|once|on|of|than|every|each|certain) others?\b|\b(?:edited|finished|completed|done|complete|come|comes) first\b|\b(?:start|begin|starts|begins|started) on the (first) day\b|\bbefore picking up another\b|\b(?:which|that|they|[a-z]+s) last\b|\b(?:without|no) (?:a |any )?(?:breaks?|pauses?|rests?)\b"
    ));
    page.own(re!(r", (none)\)|\bnothing (first|else)\b|\b(?:from|of|on|for) (earlier ones|other ones|others)\b"));
    page.own(re!(
        r"\b(some of (?:them|the [a-z]+)) (?:have to|must|can only|can't|cannot|depend|need|rely)\b|\bfor (some of them)\b|\bfrom the (first) [^.;]{0,40}\bto the last\b|\bfrom the first [^.;]{0,40}\bto the (last)\b|\b(?:stop|leave|break)[^.;]{0,30} in the (middle)\b|\bnumber of (extra|additional) [a-z]+ that\b|\b(largest|greatest|smallest|minimum) number of\b|\bthe (other) [a-z]+ (?:being )?(?:unchanged|on time|as stated|as planned|unaffected)\b|\bby (one of the) [a-z]+\b|\b(?:passed|handed|moved|given|switched) (?:on |over )?to (?:the |an?)?(other|another)\b|\b(either of (?:them|the)) (?:can|may|could)\b|\bdo (any of the) [a-z]+\b"
    ));
    let seen = page.seen().to_string();
    let soonest = re!([concat!(
        r"\b(?:least|fewest|minimum|minimal|shortest|smallest|soonest|earliest|quick\w*|fast\w*",
        r"|makespan|at best|in how few|critical path|length of the (?:whole |entire )?[a-z]+|how ",
        r"(?:long|soon|many (?:days|hours|weeks|minutes|months|seconds)))\b",
    ),]);
    let slack = re!([concat!(
        r"\b(?:over-?r[ua]n\w*|overshoot\w*|slack|float|delay\w*|slip\w*|longer|late(?:ness)?|spare",
        r"|leeway|margin|buffer|postpon\w*|prolong\w*|extend\w*|stretch\w*|extra|absorb\w*|wiggle",
        r"|cushion|(?:run|runs|go|goes) over|drag\w*)\b",
    ),]);
    let asked = soonest.find(&seen)?.start();
    if !one_unit(&mut page) || !wants(&page, &lengths()) || !of_the_whole(&page, &kinds) {
        return None;
    }
    let free_hands = re!([concat!(
        r"\b(?:same time|at once|simultaneous\w*|(?:in )?parallel|concurrent\w*|overlap\w*|side by",
        r" side|alongside|(?:run|runs|running|go|goes|going|done|work|works|worked|working|worked on",
        r"|proceed|happen|on|on with|out|place|performed|way|started|tackled|handled|undertaken)",
        r" together|unlimited|(?:no|without) (?:any )?(?:[a-z]+ )?(?:limit\w*|cap|restriction\w*",
        r"|constraints?)|any number|as many|enough|plenty|plentiful|lots of|all the (?:hands|people",
        r"|workers|staff|help)|no shortage|not a constraint|to spare|kept waiting)\b",
    ),]);
    let answer = match (crew, form) {
        (Some(crew), Form::Digits) => {
            // Work that may be paused or shared is another problem.
            let other = re!([concat!(
                r"\b(?:paus\w*|interrupt\w*|(?:may|can|could|be) split|splitting|resum\w*|hand(?:ed|ing|s)? ",
                r"(?:it )?over|pass(?:ed|es)? (?:it )?(?:on|to)|swap\w*|switch\w*|(?:can|may|could|be)",
                r" share\w*|break|breaks|stop\w*|help|helps|helping|jointly|team up|cooperat\w*|collaborat\w*",
                r"|unlimited|no limit|any number|together on|by (?:both|all)|(?:both|all|two) [a-z]+ ",
                r"(?:together|jointly)|work(?:s|ing)? together|needs? (?:both|two|all))\b",
            ),]);
            // That a task is one worker's from start to end must be said.
            let rule = re!([concat!(
                r"\b(?:at a time|(?:start|beginning|first|begin) to (?:finish|end|last)|whole (?:[a-z]+ )?",
                r"(?:time|length|duration|run)|unbroken|continuous(?:ly)?|non-?preempt\w*|preemption|without ",
                r"(?:a |any )?(?:break|interruption|pause|stopping|stop)|no (?:interruptions?|breaks?|pauses?",
                r"|stopping)|(?:not|never|cannot be)(?: be)?(?: moved or| paused or)? (?:interrupted|broken",
                r" off|stopped|paused|split)|break it off|(?:stays?|works?|working|sticks?|keeps?|leaves?",
                r"|remains?|occup\w+|busy)\b[^.;]{0,50}\buntil|until (?:it is|it's|that job is|the job is|it",
                r" has been) (?:finished|done|complete|completed|over)|(?:through )?to the end|(?:carries",
                r"|sees) it through|sticks with|stays (?:on|with)|uninterrupted|in one go|non-?stop|once (?:it",
                r" is |it's |it has been )?(?:started|begun)|(?:paused|interrupted|split|handed over))\b",
            ),]);
            if !rule.is_match(&seen) || about.is_some() || allowed(&page, other) {
                return None;
            }
            shared(&tasks.lengths, &needs, crew)?.to_string()
        }
        (None, form) => {
            // Where nobody is said to do the tasks, hands are no limit.
            let who = re!([concat!(
                r"\b(?:works? alone|own|myself|himself|herself|yourself|at a time|single|crews?|teams?|staff",
                r"|persons?|people|hands?|he|she|i|we|my|who|by one|only one|machines?|resources?)\b",
            ),]);
            let workers = words(&seen, 0).into_iter().any(|(_, word)| {
                WORKERS
                    .iter()
                    .any(|known| *known == word || known.strip_suffix('s') == Some(word))
            });
            if !allowed(&page, free_hands)
                && (workers || who.is_match(&seen) || free_hands.is_match(&seen))
            {
                return None;
            }
            match (form, about) {
                (Form::Digits, None) => whole.to_string(),
                (Form::Keys(keys), Some((at, task))) => {
                    let sentence = page.sentence(at.start);
                    let text = page.seen_in(sentence.clone()).to_string();
                    let kept = re!([
                        concat!(
                            r"\b(?:without|unchanged|unaffected|still|same|staying put|(?:total )?(?:float|slack) (?:time",
                            r" )?(?:of|for|in|on)|(?:not|never|no) (?:[a-z]+ )?(?:delay\w*|lengthen\w*|chang\w*|affect\w*",
                            r"|push\w*|increas\w*|extend\w*|need|take|last|grow|mov\w+|suffer)|before (?:the|it|that",
                            r"|this))\b",
                        ),
                        r"n't (?:[a-z]+ )?(?:delay|lengthen|chang|affect|push|increas|extend|take|need|mov)",
                    ]);
                    // How late a task may start is another figure.
                    let clock = re!(
                        r"\bhow late (?:can|could|may|might)\b[^.;]*\b(?:start|begin|finish|end)\b|\blatest\b"
                    );
                    let astray = left.iter().any(|(span, _)| !sentence.contains(&span.start));
                    if !slack.is_match(&text)
                        || !kept.is_match(&text)
                        || clock.is_match(&text)
                        || astray
                    {
                        return None;
                    }
                    for (span, _) in &left {
                        page.cross(span.clone());
                    }
                    let after = longest_after(&tasks.lengths, &needs, &start)?;
                    let used = finish.get(task)?.checked_add(*after.get(task)?)?;
                    let spare = whole.checked_sub(used)?;
                    // The two questions, in the order they are put.
                    let cut = text
                        .get(..at.start - sentence.start)
                        .and_then(|lead| lead.rfind(", and ").or_else(|| lead.rfind(" and ")))
                        .unwrap_or(0);
                    let (one, two) = (text.get(..cut).unwrap_or(""), text.get(cut..).unwrap_or(""));
                    let whole_first = asked < sentence.start + cut || cut == 0;
                    #[rustfmt::skip]
                    let total: &[&str] = &[
                        "duration", "days", "weeks", "hours", "minutes", "months", "seconds", "time",
                        "total", "length", "project", "finish", "makespan", "minimum", "shortest",
                        "whole", "completion", "end", "fastest", "min", "least", "overall", "span",
                        "schedule", "critical", "earliest", "release",
                    ];
                    let own = names.get(task)?.to_ascii_lowercase();
                    #[rustfmt::skip]
                    let give: &[&str] = &[
                        "slack", "overrun", "spare", "float", "delay", "margin", "buffer", "leeway",
                        "extra", "slip", "cushion", "late", "wiggle", "slippage", "room", "stretch",
                        "give", "tolerance", "overshoot", "extension", "postpone", "lateness", "grace",
                        "reserve", "over", "delayed", "prolong", "allowance", own.as_str(),
                    ];
                    let (roles, clauses, values) = if whole_first {
                        ([total, give], [one, two], [whole, spare])
                    } else {
                        ([give, total], [two, one], [spare, whole])
                    };
                    let bare: Vec<String> = keys.iter().map(|key| bare_key(key)).collect();
                    let which = order_keys(&bare, roles, clauses, true)?;
                    let mut object = crate::harness::ordered::Object::new();
                    for (key, role) in keys.iter().zip(which) {
                        object.insert(key.clone(), serde_json::Value::from(*values.get(role)?));
                    }
                    object.to_string()
                }
                _ => return None,
            }
        }
        _ => return None,
    };
    // Talk of delay belongs only in the question about one task.
    let asides = page.sentences().into_iter().any(|(span, _)| {
        !left.iter().any(|(at, _)| span.contains(&at.start))
            && slack.is_match(page.low().get(span).unwrap_or(""))
    });
    if asides {
        return None;
    }
    let rules = Rules {
        asks: re!([concat!(
            r"\b(?:least|fewest|minimum|minimal|shortest|smallest|soonest|earliest|quick\w*|fast\w*",
            r"|makespan|at best|how few|critical path|length of the|how (?:long|soon|many (?:days|hours",
            r"|weeks|minutes|months|seconds))|over-?run\w*|slack|float|delay\w*|slip\w*|spare|leeway",
            r"|late)\b",
        ),]),
        deny: re!([
            r"\b(?:does not|doesn't) matter\b|\bcounts? (?:as|for|double)\b",
            r"\bboth (?:[a-z]+ ){1,6}together\b",
            concat!(
                r"\b(?:earliest (?:start|finish) (?:time )?of|latest (?:start|finish)|start time of|which ",
                r"(?:task|job|step|activity|activities|tasks|jobs|steps) (?:is|are|should|to|must|lies?|has",
                r"|have)|list (?:the|all|them|which)|sequence|free float|successors?|idle|costs?|crash\w*",
                r"|budget|deadline|probab\w*|expected|optimistic|pessimistic|lag|lead time|set-?up|travel\w*",
                r"|changeover|holidays?|weekends?|shifts? (?:of|ends?|is|are|lasts?)|(?:per|night|day) shift",
                r"|overtime|speed|faster|slower|rate|efficien\w*|skill\w*|qualified|speciali\w*|how many ",
                r"(?:workers|people|hands|machines)|fewest (?:workers|people)|minimum number of (?:workers",
                r"|people)|cooling|drying|gap|wait(?:ing)? time|between tasks|hired?|hiring|joins?|joined",
                r"|recruit\w*|quits?|sick|absent|unavailable|arrives?|leaves (?:early|after|at|the|before|for)",
                r"|laid off|fired|add(?:ing)? (?:a|another|one more)|at least (?:a|an|one)|most of|on average",
                r"|longest (?:time|path|chain|task|job|possible|duration)|maximum (?:time|duration)|slowest",
                r"|worst|working day|works? only (?:on|from)|part-?time|take turns|taking turns|tools?",
                r"|mornings?|afternoons?|only [a-z]+ (?:can|may|knows?|is able))\b",
            ),
        ]),
        plain: re!([
            r"\b(?:neither|no) [a-z]+ (?:works on|does|handles) more than (?:one|~) [a-z]+ at a time\b",
            r"\bat once\b|\bever has more than one [a-z]+ on the go\b",
            r"^(?:unlimited|unrestricted|enough|plenty of)\b",
            r"^no (?:resource |other )?(?:limits?|constraints?|restrictions?)$",
            concat!(
                r"\b(?:by|occupies|needs|takes) (?:just |only )?(?:one|a single|exactly one) [a-z]+\b(?:$|,|",
                r" from | without | for its | until | at a time| continuously| throughout)",
            ),
            r"^(?:an?|each|every|no|one)\b.*\b(?:one|a single) [a-z]+ (?:at a time|per|at once)\b",
            r"\bone (?:[a-z]+ )?(?:per [a-z]+|each)? ?at a time\b(?: each)?$",
            r"\b(?:interchangeable|identical|equally (?:skilled|able|good|fast)|the same skills)\b",
            concat!(
                r"^(?:a started|once|an?|each)\b.*\b(?:never|not|without) (?:be )?(?:interrupt|paus|stop|split",
                r"|broken|left)",
            ),
            r"\bany number of [a-z]+\b.*\b(?:parallel|at once|same time|together|side by side)\b",
            r"\bbegun\b.*\b(?:finish|complete)|\bfinishes [a-z ]+ once begun\b",
            r"^the table (?:shows|gives|lists) (?:the|each|every)\b",
            r"^(?:immediate )?(?:predecessors|prerequisites)$",
            r"\bable to (?:do|carry out|handle|take) (?:every|any|all|each)\b",
            concat!(
                r"^(?:the )?(?:remaining|others?|[#~]|rest)(?: [a-z]+)? (?:have|has|need|depend on) (?:none",
                r"|nothing|no [a-z]+)$",
            ),
            r"\bmakes no difference (?:who|which)\b|\bdoes not matter (?:who|which)\b",
            r"^(?:resource-constrained|critical path)|^(?:there are |we have )?(?:only|just) [#~] ",
            r"^[a-z ]+ (?:has|have|consists? of|involves?|is made up of) [#~] [a-z]+$",
            r"\bno (?:limit|restriction)\b",
            concat!(
                r"^(?:maximum|largest|minimum|shortest|greatest)\b.*\b(?:delay|duration|time|slack",
                r"|unchanged)\b",
            ),
            r"^(?:predecessors|prerequisites|precedence|dependencies)\b",
            r"^(?:activity|task|job|stage|step)s?: |\bdone [#~] alone\b",
            concat!(
                r"^[#~] [a-z ]{3,30} (?:are|need|have) (?:booked|planned|listed|needed|to be done|waiting",
                r"|scheduled|on the list)\b[a-z ]*$",
            ),
            r"\b(?:enough|plenty of|sufficient|ample) [a-z]+ (?:for|to|so)\b|\b(?:big|large) enough\b",
            concat!(
                r"\b(?:free|able|ready) to (?:start|begin)\b.*\b(?:immediately|at once|straight away|any time",
                r"|right away)",
            ),
            r"\bis (?:given|assigned|allotted) to (?:just |only |exactly )?one\b",
            r"\b(?:able|free|allowed) to [#~]$|\bnever kept waiting\b",
            concat!(
                r"\b(?:finish|complete)(?:es)? (?:whatever|what|any [a-z]+) [a-z]+ (?:start|begin|starts",
                r"|begins)\b",
            ),
            r"^beyond its stated time$|^everything else (?:being|is|going) on time$",
            r"^(?:helpers|hands|people|workers) are plentiful$",
            r"^(?:one|a single) [a-z]+ per [a-z]+ at any moment$",
            r"^needed to (?:complete|finish) (?:all )?(?:the )?[a-z]+$",
            r"^(?:one|start|beginning) to (?:finish|end)$|^so on(?: in order)?$",
            r"^having (?:started|begun) (?:it|an? [a-z]+)$",
            r"^(?:does|will) the (?:whole|entire) [a-z-]+ take$",
            r"^determine the length of the critical path$",
            r"^there are enough [a-z]+ (?:that|so that) no [a-z]+ is ever kept waiting for [a-z ]+$",
            r"^no stopping an? [a-z]+ part-way$",
            concat!(
                r"^(?:once )?an? [a-z]+(?: that has been| once)? (?:started|begun|is begun|is started)(?: is ",
                r"(?:finished|completed) by the same [a-z]+ ?~?)?$",
            ),
            r"^sees it through to the end(?: ~)?$|^that all ~ [a-z]+ are loaded at the same time$",
            r"^(?:nobody|no [a-z]+) works on ~ [a-z]+ at once$",
            r"^(?:is|will) the [a-z]+ (?:be )?(?:complete|finished|done)$|^once an? [a-z]+ is begun$",
            r"^an? [a-z]+ that has been started is carried through to the end ~$",
            r"^the minimum [a-z]+ for all [a-z]+$|^a list of ~ [a-z]+$|^to get through all the [a-z]+$",
            concat!(
                r"\bonce (?:an? |the )?(?:[a-z]+ )?(?:is |has been |it's |it is |they are )?(?:begun|started",
                r"|in|ready)\b",
            ),
            r"\b(?:stays?|remains?) (?:on|with|at|in|until)\b|^then the [a-z]+ that have to\b",
            r"\bbreak (?:it|one) off\b|\bhaving (?:started|begun) an? [a-z]+\b",
            r"\bleave the answer to unchanged\b|\bfollow the arrow\b",
            r"\boccupied with (?:one|a single) [a-z]+ at a time\b|\bon the go\b|\ba free pair of hands\b",
            r"\bfor all available [a-z]+ to be worked on together\b",
            r"\bnot named on the left of an? [a-z]+\b|\bas many [a-z]+ at once as\b",
        ]),
        known: re!([
            concat!(
                r"\b(without) (?:not )?(?:delaying|lengthening|making|changing|affecting|moving|prolonging",
                r"|putting|pushing|extending|increasing|altering|holding|shifting|the [a-z]+ (?:being",
                r"|finishing|getting|taking|becoming))\b",
            ),
            concat!(
                r"\b(if|while|when) [#~] (?:overruns?|slips?|(?:[a-z]+ )?(?:kept|keeps?|stays?|runs?|are|is",
                r"|finish\w*))\b",
            ),
            concat!(
                r"\b(if|when) (?:activities|tasks|jobs|steps|stages|several|as many|any number)[a-z ]{0,30}",
                r"(?:parallel|at the same time|at once|overlap|side by side)",
            ),
            r"\b(counting) from the (?:moment|start|beginning)\b",
            r"\b(if) (only) (?:the |this |job |task )*(?:[#~]|this|it)",
            r"\b(only) (?:this|that) (?:task|job|step|one|activity|stage)\b",
            r"\b(so that) (?:the|this) [a-z]+ (?:is|does|ends|finish|still)",
            r"\b(so that) (?:the|this) [a-z]+ (<not>)",
            concat!(
                r"\b(<not>) (?:be |ever )?(?:interrupt\w*|stop\w*|paus\w*|leave|left|break|broken|split",
                r"|divided|handed|abandon\w*|swap\w*|matter|depend|rely)\b",
            ),
            concat!(
                r"\b(<not>) (?:be )?(?:start\w*|begin|begun)\b[^.;]{0,60}\b(until|before)\b (?:every |each ",
                r"|all (?:of )?)?(?:the |[a-z]+ ){0,3}?(?:(?:it|they|this|that|which) (?:relies|rely|depends?",
                r"|needs?|follows?|waits?|builds?|requires?)|(?:its|their|the|all|listed) (?:[a-z]+ )?",
                r"(?:prerequisites?|predecessors?|needed [a-z]+|listed [a-z]+|[a-z]+ (?:listed|named|given",
                r"|shown|before (?:it|them)))|(?:those|these|they|[#~]+) (?:are|is|have|has)|[#~]+|[#~])",
            ),
            r"\b(<not>) in [#~] [a-z]+ at (?:once|a time|the same time)\b|\b(do not|does not) [#~]",
            r"\b(<not>) need (?:any )?more [a-z]+$",
            concat!(
                r"\b(<not>) until (?:every |each |all (?:of )?)?(?:the |[a-z]+ ){0,3}?(?:(?:it|they|this|that",
                r"|which) (?:relies|rely|depends?|needs?|follows?|waits?|builds?|requires?)|(?:its|their|the",
                r"|all|listed) (?:[a-z]+ )?(?:prerequisites?|predecessors?|needed [a-z]+|listed [a-z]+|[a-z]+ ",
                r"(?:listed|named|given|shown|before (?:it|them)))|(?:those|these|they|[#~]+) (?:are|is|have",
                r"|has)|[#~]+)",
            ),
            concat!(
                r"\b(<not>) (?:do|take|paint|handle|carry out|work on|make|perform|run|manage|tackle|see to|go",
                r" in|cope with|bake|attend to|deal with) (?:more than one|[#~])",
            ),
            r"\b(before) (?:it|they|that [a-z]+|this) (can|may) (?:start|begin|go)",
            concat!(
                r"\b(must|has to|have to|needs? to|can|could|may|might|cannot|can't|must not)(?: not)?(?: ",
                r"(only))?(?: be)? (?:start\w*|begin|begun|go in|go on|go ahead|proceed|be done|done|carried",
                r" out|tackled)(?: (only))?\b[^.;]{0,30}?\b(until|before|when|once|if|after)\b (?:every |each ",
                r"|all (?:of )?|both )?(?:the |[a-z]+ ){0,3}?(?:(?:it|they|this|that|which) (?:relies|rely",
                r"|depends?|needs?|follows?|waits?|builds?|requires?)|(?:its|their|the|all|listed) (?:[a-z]+",
                r" )?(?:prerequisites?|predecessors?|needed [a-z]+|listed [a-z]+|[a-z]+ (?:listed|named|given",
                r"|shown|before (?:it|them)))|(?:those|these|they|[#~]+) (?:are|is|have|has)|[#~]+)",
            ),
            concat!(
                r"\b(must|has to|have to|needs? to|should) (?:wait|be [a-z]+ (?:before|after))\b(?: for|",
                r" until)?[^a-z.;]*[#~]",
            ),
            r"\b(have to|must|has to) wait:|\bwait (until|till)[^a-z]*[#~]",
            r"[#~][^.;:]{0,10}(can|may) (?:start|begin)",
            r"\b(before)[^a-z]*[#~] (can|could|may|might) (?:start|begin)|\bcompleted (before)[^a-z]*[#~]",
            concat!(
                r"\b(can|could|may|might)(?: (?:all|also|be|run|go|go on|start|begin|proceed|take place|done",
                r"|carried out|worked on|in progress|in hand|happen|under way|as many [a-z]+ as [a-z]+ [a-z]+",
                r"|several|many|[a-z]+ put people on|be in|be at)){0,5} (?:overlap|in parallel|at (?:the same",
                r"|one) time|in the same time|at once|side by side|together|simultaneously|concurrently|in",
                r" progress)\b",
            ),
            concat!(
                r"\b(can|could|may|might) (?:start|begin|go) (?:straight|right|at once|immediately|at [#~]|on",
                r" [#~]|from the|[#~]|when it is ready)",
            ),
            r"\b(can|could|may|might) overlap\b|\b(can|could|may|might) put people on as many\b",
            concat!(
                r"\b(?:any|either|every|each|both|all)(?: one)?(?: of (?:the|them|us|these|[#~]+))?(?:",
                r" [a-z]+)? (can|could|may|might) (?:do|take|paint|handle|carry out|work on|make|perform|run",
                r"|manage|tackle|see to|go in|cope with|bake|attend to|deal with) (?:any|every|either|all|each",
                r"|[#~]+)\b",
            ),
            concat!(
                r"\b(?:he|she|they|we|it) (can|could|may|might) (?:do|take|paint|handle|carry out|work on|make",
                r"|perform|run|manage|tackle|see to|go in|cope with|bake|attend to|deal with) (?:any|every)\b",
            ),
            concat!(
                r"\b(can|may|could|does|do)(?: each)? (?:(only) )?(?:do|take|paint|handle|carry out|work on",
                r"|make|perform|run|manage|tackle|see to|go in|cope with|bake|attend to|deal with) (?:(only)",
                r" )?(?:at most )?(?:one|a single|[#~]+) [a-z]+ (?:at|in) (?:a|one|any|once)\b",
            ),
            r"\bbut (only) one at a time\b",
            concat!(
                r"\b(can|may) (?:do|take|paint|handle|carry out|work on|make|perform|run|manage|tackle|see to",
                r"|go in|cope with|bake|attend to|deal with) (only) one\b",
            ),
            concat!(
                r"\bno(?: [a-z]+| one)? (can|could|may|might) (?:be )?(?:(?:do|take|paint|handle|carry out",
                r"|work on|make|perform|run|manage|tackle|see to|go in|cope with|bake|attend to|deal with)",
                r"|interrupted|split|paused|stopped)\b",
            ),
            concat!(
                r"\b(cannot|can't|may not|must not) (?:(?:do|take|paint|handle|carry out|work on|make|perform",
                r"|run|manage|tackle|see to|go in|cope with|bake|attend to|deal with)) (?:more than one|[#~])",
            ),
            concat!(
                r"\b(cannot|can't|may not|must not) (?:be )?(?:paused?|interrupt(?:ed)?|stop(?:ped)?|split",
                r"|broken|break|moved|handed|hand|left|leave|divided|abandon(?:ed)?|swap(?:ped)?)\b",
            ),
            r"\b(must|has to|have to|needs to) (?:then )?(?:finish|complete|stay|see|carry) (?:it|with)\b",
            concat!(
                r"\b(must|has to|have to|needs to) be (?:done|completed|finished|handled|carried out|seen) ",
                r"(?:through )?(?:by|without|in one)\b",
            ),
            concat!(
                r"\b(until|till|before) (?:it is|it's|he|she|that [a-z]+ is|the [a-z]+ is|it has been) (?:done",
                r"|finished|complete\w*|has|over)",
            ),
            r"\b(until|before) (?:finishing|leaving|starting|picking up|moving on)\b",
            concat!(
                r"\b(needs?|requires?) (?:(?:exactly|just|only) )?(?:one|a single) [a-z]+(?: for its|,|$| to|",
                r" throughout| from)",
            ),
            r"\b(don't|doesn't|won't) (?:matter|stop|leave|pause|break|swap|hand)\b",
            r"[#~] [a-z ]{0,20}(must|have to|need to|has to) [a-z]",
            concat!(
                r"\b(must|has to|have to|need to|needs to) (?:do|get through|carry out|finish|complete|deal",
                r" with)\b[^.;]{0,20}[#~]",
            ),
            r"[#~][^.;]{0,20}\b(must) be done\b",
            r"\b(needs?|requires?)(?: these| this many| the following|:| [a-z]+)?[ a-z]{0,10}[:#~]",
            r"\bit (needs|requires)\b",
            r"\b(?:time|hours?|days?|weeks?|minutes?|people|tasks|[a-z]+s) (?:are )?(needed|required)\b",
            r"\b(needed|required) (?:for|by) (?:each|every)\b|\bthe (needed|required) [a-z]+\b",
            concat!(
                r"\b(must|has to|have to|needs? to) (?:already )?(?:be |have been )?(?:[a-z]+ )?(?:complete\w*",
                r"|finished|done|ready|over|edited|follow|come|respected)\b ?(?:first|(before\w*|after)(?: it|",
                r" this| that| they)?(?: [a-z]+){0,2}|[#~]|\||$)",
            ),
            r"\b(must) (?:follow|come (?:after|before))\b",
            r"\b(?:finished|completed|done|complete|over) (before)(?:hand)?\b",
            r"\bduration (?:in [a-z]+ )?is given (after) each\b",
            r"\b(after|before) (?:which|each letter|it)\b|\brules (allow)\b",
            concat!(
                r"\b(can|could|may|might) (?:absorb|be (?:delayed|extended|prolonged|lengthened|late)|overrun",
                r"|slip|run over|be done is|have everything)",
            ),
            r"\b(?:which|earliest|soonest)[a-z ,]{0,40} (can|could|may|might)\b",
            r"\bit (may|can) be assumed\b|\b(at most) (?:one|[#~])",
            concat!(
                r"\b(must|has to|have to|needs? to) (?:already )?(?:be|have been) (?:[a-z]+ )?(?:complete\w*",
                r"|finished|done|over) (before) (?:it|they|that [a-z]+) (can|may|could)?",
            ),
            r"\b(can|may) be (?:done|taken|handled|made) by (?:either|any|each)\b",
            r"\b(?:rules|order) (allows?)\b|\b(only) one [a-z]+ (?:is|works|at|available|\()",
            r"\bwhat (must|has to) (?:be|follow|come)\b",
            concat!(
                r"\b(can't|cannot|can|may|must)(?: not)?(?: (only))?(?: be)? (?:start(?:ed)?|begin|begun|go",
                r" in)(?: (only))?[^a-z.;]*[#~]",
            ),
            concat!(
                r"\b(can|could|may|might) be (?:started|begun) (?:straight|right|at once|immediately|at [#~]",
                r"|on (?:the )?[#~])",
            ),
            r"\b(can|could|may|might) (?:start|begin) on the [#~]",
            r"\bbefore (?:it|they|that [a-z]+|this) (can|may) (?:start|begin|go)",
            r"\b[a-z]+s (only) one [a-z]+ at (?:a|one) time",
            r"\b(must|has to|have to) be (?:[#~]|respected|obeyed|kept to)",
            concat!(
                r"\bneither [a-z]+ (can|could|may|might) (?:do|take|paint|handle|carry out|work on|make",
                r"|perform|run|manage|tackle|see to|go in|cope with|bake|attend to|deal with) [#~]",
            ),
            concat!(
                r"\bhow (?:long|much|many [a-z]+)(?: [a-z]+){1,3} (can|could|may) (?:overrun|slip|be (?:late",
                r"|delayed|extended))\b",
            ),
            concat!(
                r"\b(?:any|either|every|each|both|all)(?: of (?:the|them|us|these))?(?: [a-z~#~]+){0,2} (can",
                r"|may|could) (?:be given |be put on )?[a-z]+(?: out| on)? (?:any|every|either|all|each)\b",
            ),
            concat!(
                r"\b(can|may) be (?:started|begun|done|worked on) (?:at any (?:time|moment|point|stage)",
                r"|whenever|from the)",
            ),
            r"\bwhat(?:ever)? (?:is ready|is free) (can|may)\b",
            r"\ball (?:[#~]|~) (can|may) do (?:any|every)\b",
            concat!(
                r"\b(must|has to|have to|needs? to|can|could|may|cannot|can't) (?:go ahead|start|begin|proceed",
                r"|be started) (?:only )?as soon as\b",
            ),
            r"\b(needs?|requires?) (?:to be done|doing)\b|\bto (only) one\b|\b(can|may) be given any\b",
            r"\bwait for the [a-z]+ (?:named|listed|given|shown) (after|before)\b",
            r"\b(before) an? [a-z]+ (can|may) (?:start|begin|go|be started|be done)\b",
            concat!(
                r"\b(must|has to|have to|needs? to) (?:already )?(?:be|have been) (?:finished|done|over",
                r"|complete\w*)[^a-z]*(?:[#~]|before)",
            ),
            r"\b(must|have to|has to) (?:come|follow|wait)\b",
            r"\ball the [a-z]+ (?:it|they|we|you) (?:can|could|may) (need|want|use)\b",
            r"\ball the [a-z]+ (?:it|they|we|you) (can|could|may) (?:need|want|use)\b",
            r"\bon each other (can|may)\b|\bon [#~~] (can|may) (?:go on|run|be done|happen) together\b",
            r"\b(needs?|requires?) (?:the )?(?:following|these) [a-z ]{0,30}:? ?[#~]",
            concat!(
                r"\b(without) (?:an? |any )?(?:limit|restrictions?|constraints?|interruptions?|pre-?emption",
                r"|stop\w*|breaks?|pauses?|such a|listed|named|prerequisites|predecessors|that)\b",
            ),
            r"\b(beginning) to (?:the )?(?:end|finish)|\b(?:does not|must not|never|not) (leave)\b",
            r"\b(leave) (?:it|the answer|that|[#~])|\b(when|once) (?:we|they|an?) [a-z]*? ?starts?\b",
        ]),
        free: &[],
        licence: re!([
            r"prerequisite|dependenc|predecessor|limit|begin|start|until|before|interrupt|break|broken",
            r"paus|stop|hand|split|swap|switch|matter|which|lengthen|prolong|delay|moving the|chang|affect",
            r"push|increas|extend|longer|stated|overrun|extra|bigger|later",
            concat!(
                r"same (?:worker|fitter|person|one|[a-z]+ (?:carries|stays|finishes|works|sees|must|does",
                r"|without))",
            ),
            r"at (?:a|one) time|at once|same time|simultan|nothing|other (?:text|words)|else|shortage",
            r"constraint|restrict|condition|rules allow|as needed|need|preempt|parallel|unbroken|on the go",
            r"kept waiting|moved|never work on the same|(?:hours|minutes|days|weeks|times?|lengths?) per",
            r"difference|(?:relies|rely|depends?|relying|wait) (?:on|for)",
            r"suppose [a-z# ]{1,40}(?:overr|late|longer|delay|slip)|mention|leave|have none",
            r"if (?:only|nothing|no other|it alone|the others?)",
        ]),
        names,
    };
    sound(&page, &rules).then_some(answer)
}
