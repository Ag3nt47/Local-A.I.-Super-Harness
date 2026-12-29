//! Digit puzzles: a code or number described by conditions on its digits,
//! and a number written with letters standing for unknown digits.
use super::clauses;
use super::cond::{self, Cond};
use super::text::{cap, small, Reply};
use super::Question;

/// Whether the reply sentence asks for a string of `length` digits.
fn form(reply: Option<Reply>, length: usize) -> bool {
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

/// The first sentence: what the thing is called, how long it is (when
/// stated) and the conditions given straight away.
struct Opening {
    phrase: String,
    length: Option<usize>,
    conds: Vec<Cond>,
}

fn opening(sentence: &str) -> Option<Opening> {
    // "A safe has a four-digit code" names the owner first; try the plain
    // reading before skipping such a lead-in.
    let plain = re!(
        r"^()(?:a|an|the|my|our|his|her) (?:(",
        num!(),
        r")-digit )?([a-z]+(?: [a-z]+){0,2})( .+)?$"
    );
    let owned = re!(
        r"^(?:(?:i am|i'm) thinking of |there is |consider ",
        r"|(?:a|an|the|my|our|his|her) [a-z]+(?: [a-z]+)? (?:has|uses|opens with|is opened by",
        r"|is protected by|needs|takes|is) |(the digits of ))(?:a|an|the|my|our|his|her) (?:(",
        num!(),
        r")-digit )?([a-z]+(?: [a-z]+){0,2})( .+)?$"
    );
    [plain, owned].iter().find_map(|pattern| {
        let found = pattern.captures(sentence)?;
        let length = match cap(&found, 2) {
            "" => None,
            count => Some(small(count)?),
        };
        // After "the digits of a code", what follows is about the digits.
        let lead = if cap(&found, 1).is_empty() {
            ""
        } else {
            "its digits "
        };
        named(sentence.get(found.get(3)?.start()..)?, length, lead)
    })
}

/// Split "door code uses four different digits" into the name and the
/// conditions: the name is the shortest run of words after which the rest
/// reads as conditions.
fn named(rest: &str, length: Option<usize>, lead: &str) -> Option<Opening> {
    let mut end = 0;
    for _ in 0..3 {
        end += rest
            .get(end..)?
            .find(' ')
            .map_or(rest.len() - end, |at| at + 1);
        let phrase = rest.get(..end)?.trim_end();
        let tail = rest.get(end..)?.trim_start();
        let noun = phrase.rsplit(' ').next()?;
        let tail = ["that ", "which "]
            .iter()
            .find_map(|start| tail.strip_prefix(start))
            .unwrap_or(tail);
        let conds = if tail.is_empty() {
            lead.is_empty().then(Vec::new)
        } else {
            clauses::read(&format!("{lead}{tail}"), &["it", &format!("the {noun}")])
        };
        if let Some(conds) = conds {
            return Some(Opening {
                phrase: phrase.to_string(),
                length,
                conds,
            });
        }
        if end >= rest.len() {
            break;
        }
    }
    None
}

/// A code or number fixed by conditions on its digits.
pub(super) fn hidden(question: &Question) -> Option<String> {
    let (ask, facts) = question.low.split_last()?;
    let (first, more) = facts.split_first()?;
    if !first.contains("digit") {
        return None;
    }
    let Opening {
        phrase,
        length,
        mut conds,
    } = opening(first)?;
    let noun = phrase.rsplit(' ').next()?;
    let subjects = [
        "it".to_string(),
        format!("the {noun}"),
        format!("the {phrase}"),
        format!("this {noun}"),
    ];
    let subjects: Vec<&str> = subjects.iter().map(String::as_str).collect();
    for fact in more {
        conds.extend(clauses::read(fact, &subjects)?);
    }
    // Without a stated length, a list of the digits used fixes it.
    let length = length.or_else(|| {
        conds.iter().find_map(|cond| match cond {
            Cond::Uses(digits) => Some(digits.len()),
            Cond::Long(count) => Some(*count),
            _ => None,
        })
    })?;
    let named = |rest: &str| rest == noun || rest == phrase;
    let asked = ask == "what is it"
        || [
            "what is the ",
            "what is this ",
            "what is my ",
            "find the ",
            "work out the ",
        ]
        .iter()
        .any(|lead| ask.strip_prefix(lead).is_some_and(named))
        || ["what ", "which "].iter().any(|lead| {
            ask.strip_prefix(lead)
                .and_then(|rest| rest.strip_suffix(" is it"))
                .is_some_and(named)
        });
    if !asked || conds.is_empty() || !(2..=5).contains(&length) || !form(question.reply, length) {
        return None;
    }
    let total = 10u64.checked_pow(u32::try_from(length).ok()?)?;
    let start = if numeric(noun) { total / 10 } else { 0 };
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

/// What a question about a masked number wants.
enum Wanted {
    Number,
    Letter(u8),
    Sum(u8, u8),
    Product(u8, u8),
}

fn wanted(ask: &str, noun: &str) -> Option<Wanted> {
    let letter = |group: &str| group.bytes().next();
    if let Some(found) = re!(
        r"^(?:what is|find|determine|work out) (?:the|this) ([a-z]+)$",
        r"|^(?:what|which) ([a-z]+) is it$"
    )
    .captures(ask)
    {
        let named = found.get(1).or(found.get(2))?.as_str();
        return (named == noun).then_some(Wanted::Number);
    }
    if let Some(found) = re!(
        r"^(?:what|which) (?:is|digit is|digit does) (?:the value of |the digit )?([a-z])",
        r"(?: stand for| represent| denote)?$"
    )
    .captures(ask)
    {
        return Some(Wanted::Letter(letter(cap(&found, 1))?));
    }
    let found = re!(
        r"^what is (?:the value of )?(?:([a-z]) ?(\+|\*|plus|times) ?([a-z])",
        r"|the (sum|product) of ([a-z]) and ([a-z]))$"
    )
    .captures(ask)?;
    let (a, b, op) = if found.get(1).is_some() {
        (1, 3, cap(&found, 2))
    } else {
        (5, 6, cap(&found, 4))
    };
    let (a, b) = (letter(cap(&found, a))?, letter(cap(&found, b))?);
    Some(if matches!(op, "+" | "plus" | "sum") {
        Wanted::Sum(a, b)
    } else {
        Wanted::Product(a, b)
    })
}

/// "A and B each stand for a single digit", with an optional remark on
/// whether the digits may coincide. One group: "different" or "distinct".
macro_rules! stands {
    () => {
        concat!(
            r"([A-Za-z](?:(?:, | and |, and )[A-Za-z])*)",
            r"(?i: (?:each )?(?:stands?|represents?|denotes?|is|are)(?: each)?(?: for)? ",
            r"(?:(?:a|one|an|some|two|three|four) )?(?:(?:single|unknown|missing|one) )*",
            r"(different |distinct )?digits?(?: each)?",
            r"(?:,? ?\(?(?:they|these|the (?:two |three )?(?:letters|digits)) ",
            r"(?:may or may not|might or might not|need not|do not have to|may|can|could) ",
            r"(?:be|stand for) (?:the same|equal|different|distinct)(?: digits?)?\)?",
            r"|,? ?\(?(?:that|which) (?:may|can|might|could)(?: or may not)? be ",
            r"(?:equal|the same|different|distinct)\)?",
            r"|,? ?\(?(?:not necessarily|possibly) (?:different|distinct|equal|the same)\)?)?)$"
        )
    };
}

fn repeats(items: &[u8]) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(i, item)| items.iter().take(i).any(|seen| seen == item))
}

/// A number in which letters stand for unknown digits.
pub(super) fn masked(question: &Question) -> Option<String> {
    let first = question.raw.first()?;
    let (ask, facts) = question.low.split_last()?;
    if !first.bytes().any(|c| c.is_ascii_digit()) || facts.is_empty() {
        return None;
    }
    // Either the letters are explained first and the conditions follow, or
    // a condition comes first and the letters are explained after "where".
    let (found, inline) = if let Some(found) = re!(
        r"^(?i:in the (?:(",
        num!(),
        r")-digit )?(number|integer) )([0-9A-Za-z]{2,12})",
        r"(?i:,? (?:where )?(?:each of )?(?:the letters? )?)",
        stands!()
    )
    .captures(first)
    {
        (found, None)
    } else {
        let found = re!(
            r"^(?i:the (?:(",
            num!(),
            r")-digit )?(number|integer) )([0-9A-Za-z]{2,12}) (?P<said>.+?)",
            r"(?i:,? where |, in which )(?i:(?:each of )?(?:the letters? )?)",
            stands!()
        )
        .captures(first)?;
        let said = found.name("said")?.as_str().to_ascii_lowercase();
        (found, Some(said))
    };
    let shift = usize::from(inline.is_some());
    let mask = cap(&found, 3).as_bytes();
    let noun = cap(&found, 2).to_ascii_lowercase();
    let distinct = found.get(5 + shift).is_some();
    let names: Vec<u8> = cap(&found, 4 + shift)
        .split([',', ' '])
        .filter(|word| word.len() == 1)
        .filter_map(|word| word.bytes().next())
        .collect();
    let lower: Vec<u8> = names.iter().map(u8::to_ascii_lowercase).collect();
    let used = || mask.iter().filter(|c| c.is_ascii_alphabetic());
    let stated = cap(&found, 1).to_ascii_lowercase();
    if !(stated.is_empty() || small(&stated) == Some(mask.len()))
        || !mask.iter().any(u8::is_ascii_digit)
        || names.is_empty()
        || names.len() > 5
        || repeats(&lower)
        || names.iter().any(|c| !mask.contains(c))
        || used().any(|c| !names.contains(c))
        || mask.first() == Some(&b'0')
    {
        return None;
    }
    let subjects = ["it", &format!("the {noun}"), &format!("this {noun}")];
    let mut conds = Vec::new();
    if let Some(said) = &inline {
        conds.extend(clauses::read(said, &subjects)?);
    }
    for fact in facts.iter().skip(1) {
        conds.extend(clauses::read(fact, &subjects)?);
    }
    let wanted = wanted(ask, &noun)?;
    let known = |letter: &u8| lower.contains(letter);
    let fits = match &wanted {
        Wanted::Number => form(question.reply, mask.len()),
        Wanted::Letter(a) => known(a) && form(question.reply, 0),
        Wanted::Sum(a, b) | Wanted::Product(a, b) => {
            known(a) && known(b) && a != b && form(question.reply, 0)
        }
    };
    if !fits || conds.is_empty() {
        return None;
    }
    let mut answer = None;
    let mut digits = vec![0u8; mask.len()];
    let mut choice = vec![0u8; names.len()];
    for code in 0..10u32.checked_pow(u32::try_from(names.len()).ok()?)? {
        let mut rest = code;
        for slot in choice.iter_mut() {
            *slot = (rest % 10) as u8;
            rest /= 10;
        }
        let mut value = 0u64;
        for (slot, symbol) in digits.iter_mut().zip(mask) {
            *slot = if symbol.is_ascii_digit() {
                symbol - b'0'
            } else {
                let at = names.iter().position(|c| c == symbol)?;
                choice.get(at).copied()?
            };
            value = value * 10 + u64::from(*slot);
        }
        let clash = distinct && repeats(&choice);
        if clash || digits.first() == Some(&0) || !cond::all(&conds, value, &digits)? {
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
        // Every way of filling the letters must give the same answer.
        if answer.is_some_and(|earlier| earlier != result) {
            return None;
        }
        answer = Some(result);
    }
    answer.map(|value| value.to_string())
}
