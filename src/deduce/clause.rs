//! Checks and small readers that work on a line of symbols: sentences
//! that only set the scene, reply instructions, and clauses joined by
//! "and" or "but".

use super::gist;
use super::text::{among, count, harmless, measure, member, DANGER};
use super::world::Clue;

/// Whether a sentence only sets the scene. Its words may be unknown, but
/// none may be a word that changes the puzzle; the only symbols it may
/// hold are the `allowed` ones, the number of people and punctuation; and
/// people may appear only as the one full list of everybody. Gives
/// whether that list is there.
pub(super) fn scene(line: &str, n: usize, allowed: &[&str]) -> Option<bool> {
    let tokens: Vec<&str> = line.split(' ').filter(|t| !t.is_empty()).collect();
    let mut listed: Vec<usize> = Vec::new();
    let mut last_person = None;
    let mut unknown = 0;
    let mut strange = false;
    let mut sized = false;
    for (at, token) in tokens.iter().enumerate() {
        if let Some(person) = token.strip_prefix('@') {
            let joined = last_person.is_none_or(|before: usize| {
                tokens.get(before + 1..at).is_some_and(|gap| {
                    gap.len() <= 2 && gap.iter().all(|t| [",", "&", "or"].contains(t))
                })
            });
            let person = digit(person)?;
            if !joined || listed.contains(&person) {
                return None;
            }
            listed.push(person);
            last_person = Some(at);
        } else if let Some(word) = token.strip_prefix('?') {
            unknown += 1;
            strange |= !among(gist::CLOSED, word);
            // A tool may clear a word it knows to be harmless in its own setting.
            if among(DANGER, word) && !allowed.contains(token) {
                return None;
            }
        } else {
            // The number of people may be stated, but "three times" is
            // a different three.
            let counted = tokens.get(at + 1).and_then(|next| next.strip_prefix('?'));
            let fine = allowed.contains(token)
                || [",", ";", ":", "(", ")", "-", "&", "or"].contains(token)
                || (count(token) == Some(n) && !counted.is_some_and(measure));
            if !fine {
                return None;
            }
            sized |= count(token) == Some(n)
                || ["each", "diff", "list", "distinct", "either"].contains(token);
        }
    }
    let whole = listed.is_empty() || listed.len() == n;
    // Strange words are a story only when told of the whole group.
    let story = !strange || sized || !listed.is_empty();
    (whole && story && tokens.len() <= 60 && unknown <= 24).then_some(!listed.is_empty())
}

/// Whether a line holds something the tool reads. A sentence of unknown
/// words may be a rule in words the tool does not know, wherever it
/// stands. `light` are symbols of the tool that say nothing by themselves.
pub(super) fn speaks(line: &str, light: &[&str]) -> bool {
    line.split(' ').any(|token| {
        !(token.is_empty()
            || token.starts_with('?')
            || [",", ";", ":", "(", ")", "-", "&"].contains(&token)
            || light.contains(&token))
    })
}

/// The unknown words of a line, without their marks.
pub(super) fn unknown(line: &str) -> impl Iterator<Item = &str> {
    line.split(' ').filter_map(|t| t.strip_prefix('?'))
}

/// The text of a capture group, or nothing when it did not take part.
pub(super) fn group<'a>(caps: &regex::Captures<'a>, at: usize) -> &'a str {
    caps.get(at).map_or("", |m| m.as_str())
}

/// The single digit of an entity token.
pub(super) fn digit(text: &str) -> Option<usize> {
    text.parse().ok().filter(|_| text.len() == 1)
}

/// The people of a list such as "@0 , @1 & @2".
pub(super) fn listed(list: &str) -> Option<Vec<usize>> {
    let people: Option<Vec<usize>> = list
        .split(' ')
        .filter_map(|t| t.strip_prefix('@'))
        .map(digit)
        .collect();
    people.filter(|list| distinct(list))
}

pub(super) fn distinct<T: PartialEq>(items: &[T]) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(i, a)| items.iter().skip(i + 1).all(|b| a != b))
}

/// "Answer with the name only" once read with the reply words: "names",
/// "1 names", or the name of one of the group ("?swimmer 's names").
pub(super) fn name_only(reply: &str, nouns: &[String]) -> bool {
    re!(r"^(?:1 )?(?:that )?(?:\?[a-z]+ )?(?:'s )?names(?: (?:that )?\?[a-z]+)?$").is_match(reply)
        && unknown(reply).all(|word| member(word, nouns))
}

/// "Reply with digits only" and its usual rewordings.
pub(super) fn digits_only(reply: &str) -> bool {
    re!(r"^(?:1 )?(?:slot )?num$").is_match(reply)
}

/// A request for a JSON array of the names; gives the stated count and the
/// rest of the instruction, which says in what order.
pub(super) fn array_reply(reply: &str, nouns: &[String]) -> Option<(Option<usize>, String)> {
    // "...; reply with the array only" says the form a second time.
    let again = re!(r" ?[;,] arr$").replace(reply, "");
    let mut tokens: Vec<&str> = again.split(' ').filter(|t| !t.is_empty()).collect();
    let only = |mark: &str, tokens: &[&str]| {
        let mut places = tokens.iter().enumerate().filter(|(_, t)| **t == mark);
        places
            .next()
            .filter(|_| places.next().is_none())
            .map(|(at, _)| at)
    };
    // The form and what goes in it may come in either order, with the
    // words about the order anywhere around them: "the six names, first
    // to last, as an array".
    let names = only("names", &tokens)?;
    let before = |back: usize| {
        names
            .checked_sub(back)
            .and_then(|at| tokens.get(at))
            .copied()
    };
    // "The swimmers' names", "the six names".
    let owned = before(1) == Some("'s") && before(2).is_some_and(|t| t.starts_with('?'));
    // "The swimmers' names" are everybody's, "the medallists' names" are not.
    if owned
        && !before(2)
            .and_then(|t| t.strip_prefix('?'))
            .is_some_and(|word| member(word, nouns))
    {
        return None;
    }
    let start = if owned { names.checked_sub(2)? } else { names };
    let stated = start
        .checked_sub(1)
        .and_then(|at| tokens.get(at))
        .and_then(|t| count(t));
    let start = if stated.is_some() {
        start.checked_sub(1)?
    } else {
        start
    };
    tokens.drain(start..=names);
    let form = only("arr", &tokens)?;
    tokens.remove(form);
    // "All eight as an array of names" puts the count before the form.
    let counted = form.checked_sub(1).filter(|_| stated.is_none());
    let early = counted.and_then(|at| tokens.get(at)).and_then(|t| count(t));
    if let (Some(at), Some(_)) = (counted, early) {
        tokens.remove(at);
    }
    let stated = stated.or(early);
    let fine = unknown(reply).all(harmless) && unknown(reply).count() <= 1;
    fine.then(|| (stated, tokens.join(" ")))
}

pub(super) fn json_array(names: &[&str]) -> Option<String> {
    serde_json::to_string(names).ok()
}

/// One clause reader: the clause and the subject carried over from the
/// clause before it give a clue and the subject to carry on.
pub(super) type Clause<'a, S> = &'a dyn Fn(&str, Option<S>) -> Option<(Clue, Option<S>)>;

/// Reads "clause, and clause but clause". The whole text is tried as one
/// clause first, since "between A and B" has a joining word of its own.
pub(super) fn compound<S: Copy>(
    line: &str,
    subject: Option<S>,
    depth: usize,
    read: Clause<S>,
) -> Option<Clue> {
    // "A is not next to B, and neither is C": nor is C next to B.
    let echo = re!(r"^(@\d) (not [^,;&]+) , & nordo (@\d)$");
    let line = echo
        .replace(line, "$1 $2 , & $3 $2")
        .replace("nordo", "neither");
    let (line, _) = clause_start(&line);
    if let Some((clue, _)) = read(line, subject) {
        return Some(clue);
    }
    if depth == 0 {
        return None;
    }
    let denies = |text: &str| {
        text.split(' ')
            .any(|token| ["not", "neither", "nor", "no"].contains(&token))
    };
    for joint in re!(" (?:&|,|;) ").find_iter(line).take(10) {
        let (left, right) = (line.get(..joint.start())?, line.get(joint.end()..)?);
        let (right, turned) = clause_start(right);
        // "..., nor does she live in 2" denies what follows it.
        let denied = right.strip_prefix("nor ").map(|rest| format!("not {rest}"));
        let right = denied.as_deref().unwrap_or(right);
        if let Some((first, carried)) = read(left.trim_matches([' ', ',']), subject) {
            // "A is not before B and after C" may deny both halves or
            // only the first. "But", a denial of its own or a subject of
            // its own settles which.
            let next = re!(" (?:&|,|;) ")
                .find(right)
                .map_or(right.len(), |m| m.start());
            let own = right.get(..next).is_some_and(denies);
            if denies(left) && !turned && !own && compound(right, None, depth - 1, read).is_none() {
                continue;
            }
            if let Some(rest) = compound(right, carried.or(subject), depth - 1, read) {
                return Some(Clue::All(vec![first, rest]));
            }
        }
    }
    None
}

// A clause without the joining words in front of it, and whether "but" was one.
fn clause_start(clause: &str) -> (&str, bool) {
    let clause = clause.trim_matches([' ', ',', ';']);
    let clause = clause.strip_prefix("& ").unwrap_or(clause);
    match clause.strip_prefix("but ") {
        Some(rest) => (rest, true),
        None => (clause, false),
    }
}
