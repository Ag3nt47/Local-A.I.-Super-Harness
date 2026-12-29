//! Digit puzzles: a code or number described by conditions on its digits,
//! and a number written with letters standing for unknown digits.
use super::clauses;
use super::cond::{self, Cond};
use super::text::{cap, idle, loaded, small, words, Reply};
use super::Question;

/// Whether the reply sentence asks for a string of `length` digits.
pub(super) fn form(reply: Option<Reply>, length: usize) -> bool {
    match reply {
        None | Some(Reply::Number) => true,
        Some(Reply::Digits(n)) => usize::try_from(n) == Ok(length),
        Some(Reply::Fraction) => false,
    }
}

/// A noun for which a leading zero is not a valid first digit.
fn numeric(noun: &str) -> bool {
    matches!(noun, "number" | "integer" | "numeral" | "value")
}

/// The first sentence: the names the thing goes by, how long it is (when
/// stated) and the conditions given straight away.
struct Opening {
    names: Vec<String>,
    length: Option<usize>,
    conds: Vec<Cond>,
}

/// Read the sentence that introduces the code. A stated "four-digit" may
/// stand anywhere: the words before it only set the scene, the words after
/// it name the thing and may go on to give conditions.
fn opening(sentence: &str) -> Option<Opening> {
    let digits = re!(
        r"^(?:the|all(?: of)? the|all) (?:(",
        num!(),
        r") )?digits (?:of|in) (?:a|an|the|my|our|his|her|[a-z]+'s) (.+)$"
    );
    if let Some(found) = re!("^(.*?)(", num!(), ")-digit (.+)$").captures(sentence) {
        let length = Some(small(cap(&found, 2))?);
        let lead = cap(&found, 1).trim_end();
        // "The digits of a four-digit code add up to 9."
        if let Some(of) = digits.captures(&format!("{lead} x")) {
            let stated = cap(&of, 1);
            if !(stated.is_empty() || small(stated) == length) {
                return None;
            }
            return name(cap(&found, 3), length, "its digits ", Vec::new());
        }
        let (scene, article) = lead.rsplit_once(' ').unwrap_or(("", lead));
        let owned = article.ends_with("'s") && !loaded(article);
        let articles = ["a", "an", "the", "my", "our", "his", "her", "this", "some"];
        if !(owned || articles.contains(&article)) || !idle(scene, &[]) {
            return None;
        }
        let known = words(scene).filter(|word| word.len() > 2);
        return name(
            cap(&found, 3),
            length,
            "",
            known.map(str::to_string).collect(),
        );
    }
    if let Some(found) = digits.captures(sentence) {
        let length = match cap(&found, 1) {
            "" => None,
            count => Some(small(count)?),
        };
        return name(cap(&found, 2), length, "its digits ", Vec::new());
    }
    let found = re!(r"^(?:a|an|the|my|our|his|her) (.+)$").captures(sentence)?;
    name(cap(&found, 1), None, "", Vec::new())
}

/// The ways later sentences may point back at the thing.
fn subjects(names: &[String]) -> Vec<String> {
    let mut out = vec!["it".to_string()];
    for name in names {
        for article in ["the", "this", "my", "that"] {
            out.push(format!("{article} {name}"));
        }
    }
    out
}

/// Split "door code uses four different digits" into the name and the
/// conditions: the name is the shortest run of words after which the rest
/// reads as conditions.
fn name(rest: &str, length: Option<usize>, lead: &str, known: Vec<String>) -> Option<Opening> {
    let mut end = 0;
    for _ in 0..3 {
        end += rest
            .get(end..)?
            .find(' ')
            .map_or(rest.len() - end, |at| at + 1);
        let phrase = rest.get(..end)?.trim_end().trim_end_matches(',');
        let tail = rest.get(end..)?.trim_start();
        let noun = phrase.rsplit(' ').next()?;
        if loaded(noun) {
            return None;
        }
        // Every word of the name may come back alone, or the name whole.
        let mut names = known.clone();
        names.extend(phrase.split(' ').rev().map(str::to_string));
        if phrase != noun {
            names.push(phrase.to_string());
        }
        let conds = if tail.is_empty() {
            lead.is_empty().then(Vec::new)
        } else {
            let subjects = subjects(&names);
            let subjects: Vec<&str> = subjects.iter().map(String::as_str).collect();
            let tail = tail.strip_prefix("and ").unwrap_or(tail);
            clauses::read(&clauses::tidy(&format!("{lead}{tail}")), &subjects)
        };
        if let Some(conds) = conds {
            return Some(Opening {
                names,
                length,
                conds,
            });
        }
        if end >= rest.len() {
            break;
        }
    }
    // "... PIN for her phone": the words after the name only set the scene.
    let (noun, scene) = rest.split_once(' ')?;
    let plain = lead.is_empty() && !loaded(noun) && idle(scene, &[]);
    plain.then(|| {
        let mut names = known;
        names.push(noun.to_string());
        names.extend(words(scene).filter(|w| w.len() > 2).map(str::to_string));
        Opening {
            names,
            length,
            conds: Vec::new(),
        }
    })
}

/// Whether the closing question asks for the thing itself and nothing else:
/// a question word, a name of the thing and only everyday words around them.
/// The question with a stated length such as "the four-digit code" taken
/// out; nothing if that length is not the right one.
pub(super) fn sized(ask: &str, length: usize) -> Option<String> {
    let stated = re!(r"\b(", num!(), ")-digit ");
    match stated.captures(ask) {
        Some(found) if small(cap(&found, 1)) != Some(length) => None,
        _ => Some(stated.replace(ask, "").into_owned()),
    }
}

pub(super) fn wanted_whole(ask: &str, names: &[String], scene: &[&str]) -> bool {
    #[rustfmt::skip]
    const PLAIN: &[&str] = &[
        "what", "which", "is", "was", "the", "my", "this", "that", "it", "find", "determine",
        "work", "out", "identify", "name", "give", "state", "figure", "deduce", "can", "you",
        "tell", "me", "so", "then", "opens", "unlocks", "fits", "works", "correct", "full",
        "complete", "entire", "exact", "actual", "secret", "hidden", "mystery", "described",
        "above", "be", "am", "i", "thinking", "of", "does", "use", "uses", "have", "has", "she",
        "he", "they", "please", "must", "these", "clues", "facts", "a", "an", "to", "for", "her",
        "his", "our", "their", "in", "question", "did", "write", "wrote", "written", "down",
        "choose", "chose", "chosen", "set", "pick", "picked", "remember", "forgot", "forgotten",
        "enter", "type", "dial", "open", "unlock", "originally", "really", "being", "sought",
        "completed", "resulting", "original", "whole",
    ];
    let asks = [
        "what",
        "which",
        "find",
        "determine",
        "work",
        "identify",
        "name",
        "give",
    ];
    let mut about = false;
    for (at, word) in words(ask).enumerate() {
        let word = word.strip_suffix("'s").unwrap_or(word);
        let named = names.iter().any(|name| name == word);
        about |= named || word == "it";
        if (at == 0 && !asks.contains(&word) && !matches!(word, "so" | "can" | "then"))
            || !(named || PLAIN.contains(&word) || scene.contains(&word))
        {
            return false;
        }
    }
    about
}

/// A code or number fixed by conditions on its digits.
pub(super) fn hidden(question: &Question) -> Option<String> {
    if !question.low.iter().any(|fact| fact.contains("digit")) {
        return None;
    }
    // "Find the four-digit code whose ..." asks and describes in one go.
    let whole = match question.low.as_slice() {
        [only] => re!(r"^(?:find|determine|work out|identify|figure out|what is|name) (the .+)$")
            .captures(only)
            .map(|found| cap(&found, 1)),
        _ => None,
    };
    let (ask, facts) = question.low.split_last()?;
    let (first, more) = match whole {
        Some(whole) => (whole, facts),
        None => {
            let (first, more) = facts.split_first()?;
            (first.as_str(), more)
        }
    };
    let Opening {
        names,
        length,
        mut conds,
    } = opening(first)?;
    let subjects = subjects(&names);
    let subjects: Vec<&str> = subjects.iter().map(String::as_str).collect();
    for fact in more {
        // "They" in a sentence of its own are the digits.
        let fact = match fact.strip_prefix("they ") {
            Some(rest) => format!("its digits {rest}"),
            None => fact.clone(),
        };
        conds.extend(clauses::read(&clauses::tidy(&fact), &subjects)?);
    }
    // Without a stated length, a list of the digits used fixes it.
    let length = length.or_else(|| {
        conds.iter().find_map(|cond| match cond {
            Cond::Uses(digits) => Some(digits.len()),
            Cond::Long(count) => Some(*count),
            _ => None,
        })
    })?;
    let ask = sized(ask, length)?;
    if !(whole.is_some() || wanted_whole(&ask, &names, &[]))
        || conds.is_empty()
        || !(2..=5).contains(&length)
        || !form(question.reply, length)
    {
        return None;
    }
    let total = 10u64.checked_pow(u32::try_from(length).ok()?)?;
    // Something called a number cannot start with zero.
    let start = if names.iter().any(|name| numeric(name)) {
        total / 10
    } else {
        0
    };
    let mut found = None;
    let mut digits = vec![0u8; length];
    for value in start..total {
        let mut rest = value;
        for slot in digits.iter_mut().rev() {
            *slot = (rest % 10) as u8;
            rest /= 10;
        }
        if cond::all(&conds, value, &digits)? {
            if found.is_some() {
                return None;
            }
            found = Some(value);
        }
    }
    found.map(|value| format!("{value:0length$}"))
}
