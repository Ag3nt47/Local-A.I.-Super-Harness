//! Reading helpers shared by the puzzle tools: sentences, lists, number
//! words, entity tokens and the reply forms the tools can produce.

use super::world::Clue;

pub(super) struct Sentence<'a> {
    pub(super) text: &'a str,
    pub(super) ask: bool,
}

// A sentence ends at a full stop or question mark followed by a space or the
// end. Quoted speech stays inside its sentence, closing quote included.
pub(super) fn sentences(text: &str) -> Option<Vec<Sentence<'_>>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (at, byte) in bytes.iter().enumerate() {
        let last = bytes.get(at + 1).is_none_or(|next| *next == b' ');
        let stop = |b: Option<&u8>| matches!(b, Some(b'.' | b'?' | b'!'));
        let end = match byte {
            b'"' => {
                quoted = !quoted;
                (!quoted && last && at > 0 && stop(bytes.get(at - 1))).then_some(at + 1)
            }
            b'.' | b'?' | b'!' => (!quoted && last).then_some(at),
            _ => None,
        };
        if let Some(end) = end {
            let piece = text.get(start..end)?.trim();
            if piece.is_empty() {
                return None;
            }
            out.push(Sentence {
                text: piece,
                ask: *byte == b'?',
            });
            start = at + 1;
        }
    }
    // Text after the last full stop, or an open quote, is not a sentence.
    (!quoted && text.get(start..)?.trim().is_empty()).then_some(out)
}

/// A stated count, as a word up to twelve or as digits.
pub(super) fn count(word: &str) -> Option<usize> {
    const WORDS: [&str; 13] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    if let Some(n) = WORDS.iter().position(|w| *w == word) {
        return Some(n);
    }
    let digits = word.len() <= 2 && word.bytes().all(|b| b.is_ascii_digit());
    word.parse().ok().filter(|_| digits)
}

/// A place in an order, counted from one.
pub(super) fn ordinal(word: &str) -> Option<usize> {
    const WORDS: [&str; 8] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
    ];
    const SHORT: [&str; 8] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th"];
    let at = |list: &[&str]| list.iter().position(|w| *w == word);
    at(&WORDS).or_else(|| at(&SHORT)).map(|n| n + 1)
}

/// The members of "a, b and c", "a, b, or c" or "a and b".
pub(super) fn split_list(list: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = list.split(", ").collect();
    if let Some(last) = parts.pop() {
        let join = ["and ", "or "].iter().find_map(|j| last.strip_prefix(j));
        match join {
            Some(tail) if !parts.is_empty() => parts.push(tail),
            _ => match last.split_once(" and ").or_else(|| last.split_once(" or ")) {
                Some((a, b)) => parts.extend([a, b]),
                None => parts.push(last),
            },
        }
    }
    parts
}

fn name(word: &str) -> bool {
    let mut letters = word.bytes();
    (2..=12).contains(&word.len())
        && letters.next().is_some_and(|b| b.is_ascii_uppercase())
        && letters.all(|b| b.is_ascii_lowercase())
}

fn distinct<T: PartialEq>(items: &[T]) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(i, a)| items.iter().skip(i + 1).all(|b| a != b))
}

/// Two to eight different capitalised names from a written list.
pub(super) fn names(list: &str) -> Option<Vec<String>> {
    let parts = split_list(list);
    let fine = (2..=8).contains(&parts.len()) && parts.iter().all(|p| name(p)) && distinct(&parts);
    fine.then(|| parts.iter().map(|p| p.to_string()).collect())
}

/// Names that appear only in the clues: every capitalised word that is not
/// an ordinary sentence opener, in order of first appearance.
pub(super) fn gather_names(sentences: &[Sentence]) -> Vec<String> {
    const OPENERS: [&str; 40] = [
        "Exactly", "There", "Neither", "The", "Starting", "Who", "Which", "What", "Give", "Reply",
        "Answer", "Respond", "Return", "Only", "No", "Nobody", "At", "Each", "Both", "Either",
        "How", "List", "Going", "Name", "All", "None", "It", "We", "In", "On", "Then", "Also",
        "Between", "Everyone", "If", "Now", "Please", "State", "Write", "Use",
    ];
    let mut out: Vec<String> = Vec::new();
    for sentence in sentences {
        for word in sentence.text.split(|c: char| !c.is_ascii_alphanumeric()) {
            if name(word) && !OPENERS.contains(&word) && !out.iter().any(|n| n == word) {
                out.push(word.to_string());
            }
        }
    }
    out
}

/// Plain lower-case option words from "a x, the y or z"; `lead` lists the
/// words that may come before an option and are dropped.
pub(super) fn options(list: &str, lead: &[&str]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for part in split_list(list) {
        let bare = lead
            .iter()
            .find_map(|l| part.strip_prefix(l))
            .unwrap_or(part);
        let plain = (2..=16).contains(&bare.len()) && bare.bytes().all(|b| b.is_ascii_lowercase());
        if !plain {
            return None;
        }
        out.push(bare.to_string());
    }
    ((2..=8).contains(&out.len()) && distinct(&out)).then_some(out)
}

fn boundary(text: &str, at: usize) -> bool {
    text.as_bytes()
        .get(at)
        .is_none_or(|b| !b.is_ascii_alphanumeric())
}

/// Lower-cases a sentence and replaces every person with `@i` and every
/// value with `#c.v`, so the clue patterns do not depend on the wording of
/// the entities. An article before a value is dropped.
pub(super) fn canon(text: &str, people: &[String], values: &[Vec<String>]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        let starts = at == 0 || boundary(text, at - 1);
        let mut found: Option<(usize, String)> = None;
        if starts {
            for (i, person) in people.iter().enumerate() {
                if rest.starts_with(person.as_str()) && boundary(rest, person.len()) {
                    found = Some((person.len(), format!("@{i}")));
                }
            }
            for (c, list) in values.iter().enumerate() {
                for (v, value) in list.iter().enumerate() {
                    let same = rest
                        .get(..value.len())
                        .is_some_and(|head| head.eq_ignore_ascii_case(value));
                    let longer = found.as_ref().is_none_or(|(len, _)| value.len() > *len);
                    if same && longer && boundary(rest, value.len()) {
                        found = Some((value.len(), format!("#{c}.{v}")));
                    }
                }
            }
        }
        match found {
            Some((len, token)) => {
                out.push_str(&token);
                at += len;
            }
            None => {
                out.extend(rest.chars().next().map(|c| c.to_ascii_lowercase()));
                at += 1;
            }
        }
    }
    re!(r"\b(?:the|an|a) #").replace_all(&out, "#").into_owned()
}

/// Whether a word can stand for a member of the group a puzzle is about:
/// the group's own noun, in either number, or a general word.
pub(super) fn member(word: &str, group: &str) -> bool {
    const GENERAL: [&str; 6] = ["person", "people", "one", "other", "others", "them"];
    let single = group.strip_suffix('s').unwrap_or(group);
    GENERAL.contains(&word) || (!group.is_empty() && (word == group || word == single))
}

/// The text of a capture group, or nothing when it did not take part.
pub(super) fn group<'a>(caps: &regex::Captures<'a>, at: usize) -> &'a str {
    caps.get(at).map_or("", |m| m.as_str())
}

/// The single digit of an entity token.
pub(super) fn digit(text: &str) -> Option<usize> {
    text.parse().ok().filter(|_| text.len() == 1)
}

/// "Answer with the name only" and its usual rewordings.
pub(super) fn name_only(lower: &str) -> bool {
    re!(
        say!(),
        "(?:the |one |a single |a |that )?(?:person's |[a-z]+'s )?name(?: only| alone)?$"
    )
    .is_match(lower)
}

/// "Reply with digits only" and its usual rewordings.
pub(super) fn digits_only(lower: &str) -> bool {
    re!(
        say!(),
        "(?:the |a |one )?(?:slot |whole |single )?(?:digits|number|integer)(?: only| alone)?$"
    )
    .is_match(lower)
}

/// A request for a JSON array of the names; gives the stated count and the
/// rest of the sentence, which says in what order.
pub(super) fn array_reply(lower: &str) -> Option<(Option<usize>, &str)> {
    let caps = re!(say!(), r"a json array of the (?:(\w+) )?names\b(.*)$").captures(lower)?;
    let stated = caps.get(1).map(|m| count(m.as_str()));
    match stated {
        Some(None) => None,
        Some(n) => Some((n, group(&caps, 2))),
        None => Some((None, group(&caps, 2))),
    }
}

pub(super) fn json_array(names: &[&str]) -> Option<String> {
    serde_json::to_string(names).ok()
}

/// One clause reader: the clause text and the subject carried over from the
/// clause before it give a clue and the subject to carry on.
pub(super) type Reader<'a, S> = &'a dyn Fn(&str, Option<S>) -> Option<(Clue, Option<S>)>;

/// Reads "clause, and clause but clause". The whole text is tried as one
/// clause first, since "between A and B" has a joining word of its own.
pub(super) fn compound<S: Copy>(
    text: &str,
    subject: Option<S>,
    depth: usize,
    read: Reader<S>,
) -> Option<Clue> {
    if let Some((clue, _)) = read(text, subject) {
        return Some(clue);
    }
    if depth == 0 {
        return None;
    }
    for joint in re!(",? (?:and|but) |; ").find_iter(text).take(8) {
        let (left, right) = (text.get(..joint.start())?, text.get(joint.end()..)?);
        if let Some((first, carried)) = read(left, subject) {
            if let Some(rest) = compound(right, carried.or(subject), depth - 1, read) {
                return Some(Clue::All(vec![first, rest]));
            }
        }
    }
    None
}
