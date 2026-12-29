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
#[path = "plans/read.rs"]
mod read;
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
    if task.len() > 4096 {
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
    let any = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    let listed = any(&[":", "-"]);
    let least = any(&[
        "shortest", "least", "minim", "smallest", "how far", "how long",
    ]);
    let joining = any(&["network", "connect", "join", "link", "reach"]);
    let priced = any(&["cost", "cheap", "price", "expens", "budget"]);
    let counting = any(&["number of", "how many", "fewest", "how few"]);
    let timed = any(&["hour", "day", "week", "minute", "month", "duration"]);
    let staged = any(&["task", "job", "step", "stage", "activit", "phase"]);
    // Each tool is tried only when its tell-tale words are present.
    let gates: [(bool, Tool); 8] = [
        (least && listed, routes::shortest),
        (priced && listed && joining, routes::spanning),
        (timed && staged, schedule::plan),
        (counting && has(", ") && has(" and "), packing::bins),
        (has("coin"), packing::coins),
        (
            any(&["worth", "valu"]) && any(&[":", ";", "("]),
            packing::knapsack,
        ),
        (has("(") && counting, search::lattice),
        (has("pour") && has("fill"), search::jugs),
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

/// Fill a slot that a question may state only once.
fn once<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(value);
    Some(())
}

/// Decide which of two asked quantities each reply key names. A key is
/// matched by a role word, then by a word of the clause that asks for the
/// quantity; a key that neither settles takes the part that is left.
fn assign(keys: &[String], roles: [&[&str]; 2], clauses: [&str; 2]) -> Option<[usize; 2]> {
    let [first, second] = keys else {
        return None;
    };
    let part_of = |key: &str| {
        let key = key.to_ascii_lowercase();
        let named = |words: &[&str]| key.split('_').any(|word| words.contains(&word));
        let by_role = roles.map(named);
        // Short words turn up in a question by accident too often.
        let by_text = clauses.map(|clause| {
            key.len() >= 4
                && clause
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|word| word == key)
        });
        match (by_role, by_text) {
            ([true, false], _) | ([false, false], [true, false]) => Some(Some(0)),
            ([false, true], _) | ([false, false], [false, true]) => Some(Some(1)),
            ([false, false], [false, false]) => Some(None),
            _ => None,
        }
    };
    match (part_of(first)?, part_of(second)?) {
        (Some(a), Some(b)) if a != b => Some([a, b]),
        (Some(a), None) => Some([a, 1 - a]),
        (None, Some(b)) => Some([1 - b, b]),
        _ => None,
    }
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
#[path = "plans/reworded.rs"]
mod reworded;
#[cfg(test)]
#[path = "plans/tests.rs"]
mod tests;
