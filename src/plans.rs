//! Small optimisation problems on networks, schedules, packings and searches.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
#[allow(unused_macros)]
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "plans/packing.rs"]
mod packing;
#[path = "plans/routes.rs"]
mod routes;
#[path = "plans/schedule.rs"]
mod schedule;
#[path = "plans/search.rs"]
mod search;
#[path = "plans/timetable.rs"]
mod timetable;

type Tool = fn(&[Sentence]) -> Option<String>;

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.contains('?') {
        return None;
    }
    // Typeset dashes and quotes are read as their plain forms.
    let plain;
    let task = if task.is_ascii() {
        task
    } else {
        plain = task
            .replace(['\u{2013}', '\u{2014}', '\u{2212}'], "-")
            .replace(['\u{2018}', '\u{2019}'], "'")
            .replace(['\u{201c}', '\u{201d}'], "\"");
        if !plain.is_ascii() {
            return None;
        }
        plain.as_str()
    };
    let lower = task.to_ascii_lowercase();
    let has = |word: &str| lower.contains(word);
    let joining = has("network") || has("connect") || has("join") || has("link");
    let holding = has("hold") || has("carry") || has("take") || has("room");
    let counting = has("number of") || has("how many");
    // Each tool is tried only when its tell-tale words are present.
    let gates: [(bool, Tool); 8] = [
        (has("shortest") && has(":"), routes::shortest),
        (has("cost") && has(":") && joining, routes::spanning),
        (has("task") && (has("duration") || has(":")), schedule::plan),
        (counting && has(" that ") && holding, packing::bins),
        (has("coins") && (counting || has("which")), packing::coins),
        (has("total worth") || has("total value"), packing::knapsack),
        (has("grid") && has("(") && has("how many"), search::lattice),
        (has("pour") && has("moves"), search::jugs),
    ];
    if !gates.iter().any(|(open, _)| *open) {
        return None;
    }
    let text = task.split_whitespace().collect::<Vec<_>>().join(" ");
    let sentences = sentences(&text);
    if sentences.len() < 2 || sentences.len() > 24 {
        return None;
    }
    gates
        .iter()
        .filter(|(open, _)| *open)
        .find_map(|(_, tool)| tool(&sentences))
}

struct Sentence<'a> {
    text: &'a str,
    question: bool,
}

// A sentence ends at a full stop or question mark that is followed by a
// space or the end, so "(2,2)" and "x+1" stay whole.
fn sentences(text: &str) -> Vec<Sentence<'_>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (at, byte) in bytes.iter().enumerate() {
        let last = bytes.get(at + 1).is_none_or(|next| *next == b' ');
        if matches!(byte, b'.' | b'?' | b'!') && last {
            if let Some(piece) = text.get(start..at).map(str::trim) {
                if !piece.is_empty() {
                    out.push(Sentence {
                        text: piece,
                        question: *byte == b'?',
                    });
                }
            }
            start = at + 1;
        }
    }
    if let Some(piece) = text.get(start..).map(str::trim) {
        if !piece.is_empty() {
            out.push(Sentence {
                text: piece,
                question: false,
            });
        }
    }
    out
}

/// A stated count, as a word up to twenty or as digits.
fn count(word: &str) -> Option<usize> {
    const WORDS: [&str; 21] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    let word = word.to_ascii_lowercase();
    match WORDS.iter().position(|known| *known == word) {
        Some(n) => Some(n),
        None if word.len() <= 3 => word.parse().ok(),
        None => None,
    }
}

/// The entries of a written list: commas, semicolons and "and" separate.
fn entries(list: &str) -> Vec<&str> {
    list.split([',', ';'])
        .flat_map(|part| part.split(" and "))
        .map(|part| part.trim())
        .map(|part| part.strip_prefix("and ").unwrap_or(part).trim())
        .filter(|part| !part.is_empty())
        .collect()
}

/// A list of small whole numbers such as "47, 43 and 12".
fn numbers(list: &str) -> Option<Vec<u64>> {
    let parts = entries(list);
    if parts.is_empty() || parts.len() > 40 {
        return None;
    }
    parts.into_iter().map(number).collect()
}

fn number(text: &str) -> Option<u64> {
    let plain = !text.is_empty() && text.len() <= 7 && text.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

/// A list of one-word names such as "Ash, Birch and Cedar".
fn names(list: &str) -> Option<Vec<&str>> {
    let parts = entries(list);
    let word = |part: &&str| {
        part.starts_with(|c: char| c.is_ascii_alphabetic())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'\'')
    };
    (!parts.is_empty() && parts.len() <= 40 && parts.iter().all(word)).then_some(parts)
}

/// Whether two nouns are the same word up to a plural ending.
fn same_noun(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    let plural = |one: &str, many: &str| {
        many.strip_suffix("es") == Some(one)
            || many.strip_suffix('s') == Some(one)
            || one
                .strip_suffix('y')
                .is_some_and(|stem| many.strip_suffix("ies") == Some(stem))
    };
    a == b || plural(&a, &b) || plural(&b, &a)
}

/// Every unit or noun that was mentioned must be the same one.
fn agree(units: &[Option<&str>]) -> bool {
    let mut seen = units.iter().flatten();
    match seen.next() {
        Some(first) => seen.all(|unit| same_noun(first, unit)),
        None => true,
    }
}

/// Whether a sentence with freely worded parts contains a word that
/// could turn its meaning round.
fn denied(sentence: &str) -> bool {
    const TURNS: [&str; 12] = [
        "no", "not", "never", "nor", "neither", "rarely", "seldom", "cannot", "except", "unless",
        "without", "hardly",
    ];
    sentence
        .split(|c: char| !c.is_ascii_alphabetic() && c != '\'')
        .any(|word| TURNS.contains(&word.to_ascii_lowercase().as_str()) || word.ends_with("n't"))
}

/// Fill a slot that a question may state only once.
fn once<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(value);
    Some(())
}

/// What a reply instruction asks for, after "Reply with only" and the like.
fn reply_form(sentence: &str) -> Option<&str> {
    let found = re!(r"(?i)^(?:please )?(?:just |only )?(?:reply|respond|answer|give|write|output|return|provide|state|type|use|say|print|enter|supply)(?: me)?(?: only| just)?(?: with| in| as)?(?: only| just)? (.+)$")
    .captures(sentence)?;
    Some(found.get(1)?.as_str())
}

/// "Reply with digits only", "Give just the number", "Number only".
fn wants_digits(sentence: &str) -> bool {
    let form = reply_form(sentence).unwrap_or(sentence);
    re!(r"(?i)^(?:just |only )?(?:the |a |one |a single )?(?:final |whole |bare |plain )?(?:digits|number|integer|numeral|figure)(?: only| alone)?(?:,? (?:and )?(?:no|without)(?: any)? (?:units?|words|explanation|other text|punctuation))?$")
    .is_match(form)
}

/// The keys of "Reply with only a JSON object with the keys ... and
/// whole-number values", in the order the question lists them.
fn wants_object(sentence: &str) -> Option<Vec<String>> {
    let found = re!(r#"(?i)^a (?:single )?json object(?: only)? (?:with|having|using|that has) (?:only )?(?:the )?keys ((?:"[a-z_]{1,24}"(?:, | and |, and )?){2,6})(?:,? (?:and|with|each with|whose values are) (?:whole-number|integer|whole number|numeric|number) values|,? (?:and|with) values that are (?:whole numbers|integers))?$"#)
    .captures(reply_form(sentence)?)?;
    let keys = found.get(1)?.as_str();
    let keys: Vec<String> = re!(r#""([A-Za-z_]+)""#)
        .captures_iter(keys)
        .filter_map(|key| key.get(1).map(|m| m.as_str().to_string()))
        .collect();
    let distinct = keys
        .iter()
        .enumerate()
        .all(|(at, key)| keys.iter().skip(at + 1).all(|other| other != key));
    distinct.then_some(keys)
}

/// Decide which part of a two-part question each reply key names. A key is
/// matched by a role word list first, then by appearing in just one part.
fn assign(keys: &[String], parts: [&str; 2], roles: [&[&str]; 2]) -> Option<[usize; 2]> {
    let [first, second] = keys else {
        return None;
    };
    let part_of = |key: &str| {
        let key = key.to_ascii_lowercase();
        let by_role = roles.map(|words| words.contains(&key.as_str()));
        // Short words turn up in a question by accident too often.
        let by_text = parts.map(|part| {
            key.len() >= 4
                && part
                    .to_ascii_lowercase()
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|word| word == key)
        });
        match (by_role, by_text) {
            ([true, false], _) | ([false, false], [true, false]) => Some(0),
            ([false, true], _) | ([false, false], [false, true]) => Some(1),
            _ => None,
        }
    };
    let (a, b) = (part_of(first)?, part_of(second)?);
    (a != b).then_some([a, b])
}

/// A JSON object of whole numbers with keys in the given order.
fn object(pairs: &[(&str, u64)]) -> Option<String> {
    let mut map = serde_json::Map::new();
    for (key, value) in pairs {
        map.insert((*key).to_string(), serde_json::Value::from(*value));
    }
    serde_json::to_string(&map).ok()
}

#[cfg(test)]
#[path = "plans/tests.rs"]
mod tests;
