//! A number in which letters stand for unknown digits, fixed by what it is
//! divisible by and by conditions on its digits.
use super::clauses;
use super::codes::{form, sized, wanted_whole};
use super::cond;
use super::text::{cap, idle, loaded, small, words};
use super::Question;

/// What a question about a masked number wants.
enum Wanted {
    Number,
    Letter(u8),
    Sum(u8, u8),
    Product(u8, u8),
}

/// Read the closing question. Letters appear as marks such as "=a".
fn wanted(ask: &str, scene: &[&str]) -> Option<Wanted> {
    let letter = |group: &str| group.bytes().next();
    if let Some(found) = re!(
        r"^(?:what|which) (?:is|digit is|digit does|does) (?:the value of |the digit )?=([a-z])",
        r"(?: stand for| represent| denote| equal)?$",
        r"|^(?:find|determine|work out|give|state) (?:the value of |the digit )?=([a-z])$",
        r"|^(?:what|which) digit (?:is |does |must )?=([a-z]) (?:stand for|represent|be|denote)$"
    )
    .captures(ask)
    {
        let named = [1, 2, 3].iter().find_map(|group| found.get(*group))?;
        return Some(Wanted::Letter(letter(named.as_str())?));
    }
    if let Some(found) = re!(
        r"^(?:what is|find|determine|work out|give|state|compute|calculate) ",
        r"(?:the value of )?(?:=([a-z]) ?(\+|\*|plus|times) ?=([a-z])",
        r"|the (sum|product) of =([a-z]) and =([a-z]))$"
    )
    .captures(ask)
    {
        let (a, b, op) = if found.get(1).is_some() {
            (1, 3, cap(&found, 2))
        } else {
            (5, 6, cap(&found, 4))
        };
        let (a, b) = (letter(cap(&found, a))?, letter(cap(&found, b))?);
        return Some(if matches!(op, "+" | "plus" | "sum") {
            Wanted::Sum(a, b)
        } else {
            Wanted::Product(a, b)
        });
    }
    let names = ["number".to_string(), "integer".to_string()];
    wanted_whole(ask, &names, scene).then_some(Wanted::Number)
}

fn repeats(items: &[u8]) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(i, item)| items.iter().take(i).any(|seen| seen == item))
}

/// The masked number and the sentences with the mask written as "it" and
/// each of its letters as a mark such as "=a".
fn marked(raw: &[&str]) -> Option<(Vec<u8>, Vec<u8>, Vec<String>)> {
    let token = re!(r"\b[0-9A-Z]{2,12}\b");
    let mut mask: Option<&str> = None;
    for sentence in raw {
        for found in token.find_iter(sentence) {
            let word = found.as_str();
            let mixed = word.bytes().any(|c| c.is_ascii_digit())
                && word.bytes().any(|c| c.is_ascii_uppercase());
            if mixed && mask.replace(word).is_some_and(|earlier| earlier != word) {
                return None;
            }
        }
    }
    let mask = mask?.as_bytes();
    let mut letters: Vec<u8> = Vec::new();
    for symbol in mask.iter().filter(|c| c.is_ascii_uppercase()) {
        if !letters.contains(symbol) {
            letters.push(*symbol);
        }
    }
    if letters.len() > 5 || mask.first() == Some(&b'0') {
        return None;
    }
    let mut out = Vec::new();
    for sentence in raw {
        let mut text = String::new();
        let mut first = true;
        let mut pieces = sentence.split(' ').peekable();
        while let Some(piece) = pieces.next() {
            let bare = piece.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            let next = pieces.peek().copied().unwrap_or("");
            // A capital "A" that opens a sentence is the article unless a
            // word follows that only fits a letter.
            let article = first
                && !matches!(
                    next.to_ascii_lowercase().trim_end_matches(','),
                    "and" | "or" | "is" | "are" | "stands" | "represents" | "denotes" | "+" | "="
                )
                && !piece.ends_with(',');
            let swap = if bare.as_bytes() == mask {
                Some("it".to_string())
            } else if bare.len() == 1 && bare.bytes().all(|c| letters.contains(&c)) && !article {
                Some(format!("={}", bare.to_ascii_lowercase()))
            } else {
                None
            };
            if !text.is_empty() {
                text.push(' ');
            }
            match swap {
                Some(swap) => text.push_str(&piece.replace(bare, &swap)),
                None => text.push_str(&piece.to_ascii_lowercase()),
            }
            first = false;
        }
        out.push(text);
    }
    Some((mask.to_vec(), letters, out))
}

/// What the text says about the letters: whether it asks for different
/// digits, or `None` when a word in it is not understood.
fn lettered(clause: &str, letters: usize, length: usize) -> Option<bool> {
    #[rustfmt::skip]
    const PLAIN: &[&str] = &[
        "it", "the", "letters", "letter", "digits", "digit", "and", "each", "both", "stand",
        "stands", "for", "represent", "represents", "denote", "denotes", "is", "are", "a", "an",
        "single", "unknown", "missing", "shown", "as", "marked", "written", "labelled", "labeled",
        "called", "replaced", "by", "where", "in", "which", "has", "have", "with", "symbols",
        "placeholders", "hidden", "some", "of", "its", "whose", "been", "hide", "covered",
        "smudged", "unreadable", "blotted", "erased", "here", "decimal", "must", "be", "all",
        "they", "these", "that", "stood", "standing", "replace", "replaced", "representing",
        "denoting", "names", "named", "place", "places", "positions", "position", "blanks",
        "blank", "filled", "whole", "behind", "under", "beneath",
    ];
    // "Each letter stands for six" gives a value, not a count of digits.
    if words(clause)
        .last()
        .is_some_and(|word| small(word).is_some())
    {
        return None;
    }
    let mut distinct = false;
    for word in words(clause) {
        if word.starts_with('=') && word.len() == 2 {
            continue;
        }
        match word {
            "different" | "distinct" | "unequal" => distinct = true,
            _ => {
                if let Some(count) = small(word) {
                    // "Two unknown digits" has to match the letters used.
                    if count != letters && count != 1 && count != length {
                        return None;
                    }
                } else if !PLAIN.contains(&word) {
                    return None;
                }
            }
        }
    }
    Some(distinct)
}

/// A number in which letters stand for unknown digits.
pub(super) fn masked(question: &Question) -> Option<String> {
    let (mask, names, sentences) = marked(&question.raw)?;
    let (ask, facts) = sentences.split_last()?;
    // "Six digits are missing" has to name as many as there are letters.
    let gone = re!(
        r"\b(",
        num!(),
        r") (?:digits?|letters?) (?:is|are) (?:missing|unknown|hidden|gone",
        r"|lost|illegible|unreadable)\b"
    );
    let short = |fact: &String| {
        gone.captures(fact)
            .is_some_and(|found| small(cap(&found, 1)) != Some(names.len()))
    };
    if facts.iter().any(short) {
        return None;
    }
    // The mask may be introduced as "the six-digit number ..."; the count
    // has to be right.
    let titled = re!(
        r"\b(?:(?P<drop>in|for|of|from) )?(?:(?:the|a|an|this) )?(?:(?P<n>",
        num!(),
        r")-digit )?(?:(?:whole|positive|natural) )?(?:number|integer|numeral) it\b,?",
        r"|\b(?P<in>in|for|of) it, an? (?P<m>",
        num!(),
        r")-digit (?:whole )?(?:number|integer),?",
        r"|\b(?:the|a|an|this) (?:(?P<w>",
        num!(),
        r")-digit )?(?:whole )?(?:number|integer) (?P<as>is|was|has been) ",
        r"(?:written|given|shown|displayed|recorded|printed|expressed)(?: down)? as it\b,?"
    );
    // A remark that the letters may or may not agree changes nothing.
    let hedge = re!(
        r"(?:(?:that|which|they|these|both|the (?:two |three )?(?:letters|digits)) )?",
        r"(?:may or may not|might or might not|may|might|can|could|need not|do not have to",
        r"|do not need to|are not necessarily|not necessarily|possibly|are allowed to) ",
        r"(?:be |stand for |represent |have )?(?:coincide|(?:the )?same|equal|different",
        r"|distinct|identical|repeated|repeat)(?: (?:or|and) (?:not|different|equal",
        r"|the same|distinct))?(?: digits?| values?)?"
    );
    let subjects = [
        "it",
        "the number",
        "this number",
        "the resulting number",
        "the completed number",
        "the full number",
        "the whole number",
        "the integer",
        "the result",
    ];
    let mut conds = Vec::new();
    let mut distinct = false;
    let mut clauses = Vec::new();
    // A leading "if ..." or "given that ..." in the question states a fact.
    let split = re!(
        r"^(?:if|given that|knowing that|since) (.+), ",
        r"((?:what|which|find|determine|work out|identify)\b.+)$"
    )
    .captures(ask);
    let mut facts = facts.to_vec();
    let ask = match split {
        Some(found) => {
            facts.push(cap(&found, 1).to_string());
            cap(&found, 2).to_string()
        }
        None => ask.clone(),
    };
    if facts.is_empty() {
        return None;
    }
    for fact in &facts {
        let mut fact = fact.clone();
        while let Some(found) = titled.captures(&fact) {
            let stated = ["n", "m", "w"].iter().find_map(|group| found.name(group));
            let stated = stated.map_or("", |m| m.as_str());
            if !(stated.is_empty() || small(stated) == Some(mask.len())) {
                return None;
            }
            let dropped = ["drop", "in", "as"]
                .iter()
                .any(|group| found.name(group).is_some());
            let with = if dropped { "" } else { "it" };
            let range = found.get(0)?.range();
            fact.replace_range(range, with);
        }
        let fact = hedge.replace_all(&fact, " ; ");
        // "P and Q make it divisible by 99" says that it is.
        let fact = re!(r"\bmakes? it\b").replace_all(&fact, "; it is");
        let parts = re!(r"[;()]|,? (?:where|in which|such that|so that)\b|, and\b").split(&fact);
        clauses.extend(parts.map(|part| part.trim_matches([' ', ',']).to_string()));
    }
    for clause in clauses.iter().filter(|clause| !clause.is_empty()) {
        let about_letters = clause.contains('=')
            || ["unknown", "missing", "hidden", "letter"]
                .iter()
                .any(|cue| clause.contains(cue));
        if about_letters {
            distinct |= lettered(clause, names.len(), mask.len())?;
        } else if clause != "it" {
            let clause = re!(
                r"^(\d+) (?:divides|is a (?:factor|divisor) of|goes into) ",
                r"(?:it|the number)(?: exactly| evenly)?$"
            )
            .replace(clause, "it is divisible by $1");
            let clause = clauses::tidy(&clause);
            let clause = clause.strip_prefix("and ").unwrap_or(&clause);
            match clauses::read(clause, &subjects) {
                Some(read) => conds.extend(read),
                // "Someone wrote down it": the number is only mentioned,
                // nothing is said of it.
                None if clause.ends_with(" it") && idle(clause, &[]) => {}
                None => return None,
            }
        }
    }
    let lower: Vec<u8> = names.iter().map(u8::to_ascii_lowercase).collect();
    // The question may bring back harmless words of the setting.
    let scene: Vec<&str> = facts
        .iter()
        .flat_map(|fact| words(fact))
        .filter(|word| word.len() > 2 && !loaded(word))
        .collect();
    let wanted = wanted(&sized(&ask, mask.len())?, &scene)?;
    let known = |letter: &u8| lower.contains(letter);
    let fits = match &wanted {
        Wanted::Number => form(question.reply, mask.len()),
        Wanted::Letter(a) => known(a) && form(question.reply, 0),
        Wanted::Sum(a, b) | Wanted::Product(a, b) => {
            known(a) && known(b) && a != b && form(question.reply, 0)
        }
    };
    if !fits || conds.is_empty() || names.is_empty() {
        return None;
    }
    // The answer over every filling, and over the fillings with different
    // digits; `Err` marks more than one answer.
    let mut answers: [Option<Result<u64, ()>>; 2] = [None, None];
    let mut digits = vec![0u8; mask.len()];
    let mut choice = vec![0u8; names.len()];
    for code in 0..10u32.checked_pow(u32::try_from(names.len()).ok()?)? {
        let mut rest = code;
        for slot in choice.iter_mut() {
            *slot = (rest % 10) as u8;
            rest /= 10;
        }
        let mut value = 0u64;
        for (slot, symbol) in digits.iter_mut().zip(&mask) {
            *slot = if symbol.is_ascii_digit() {
                symbol - b'0'
            } else {
                let at = names.iter().position(|c| c == symbol)?;
                choice.get(at).copied()?
            };
            value = value * 10 + u64::from(*slot);
        }
        if digits.first() == Some(&0) || !cond::all(&conds, value, &digits)? {
            continue;
        }
        let pick = |letter: &u8| {
            let at = lower.iter().position(|c| c == letter)?;
            choice.get(at).map(|d| u64::from(*d))
        };
        let result = match &wanted {
            Wanted::Number => value,
            Wanted::Letter(a) => pick(a)?,
            Wanted::Sum(a, b) => pick(a)? + pick(b)?,
            Wanted::Product(a, b) => pick(a)? * pick(b)?,
        };
        let kinds = if repeats(&choice) { 1 } else { 2 };
        for answer in answers.iter_mut().take(kinds) {
            *answer = match *answer {
                None => Some(Ok(result)),
                Some(Ok(earlier)) if earlier == result => Some(Ok(earlier)),
                _ => Some(Err(())),
            };
        }
    }
    // Every way of filling the letters must give the same answer. When the
    // text asks for different digits, only those fillings count.
    let [free, apart] = answers;
    let answer = if distinct { apart } else { free };
    answer?.ok().map(|value| value.to_string())
}
