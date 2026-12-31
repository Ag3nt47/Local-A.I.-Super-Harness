//! Small optimisation problems on networks, schedules, packings and searches.
//! The question is read once into a page; a tool takes from it what its
//! problem must have, defers on anything left over that could change the
//! answer, and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early. A
/// list stands for any of its phrases, with `<not>` for a denied verb.
macro_rules! re {
    ([$($phrase:expr),+ $(,)?]) => {
        re!(&[$($phrase),+].join("|").replace("<not>", super::DENIED))
    };
    ($pattern:expr) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "plans/algos.rs"]
mod algos;
#[path = "plans/asked.rs"]
mod asked;
#[path = "plans/edges.rs"]
mod edges;
#[path = "plans/jobs.rs"]
mod jobs;
#[path = "plans/moves.rs"]
mod moves;
#[path = "plans/nets.rs"]
mod nets;
#[path = "plans/packs.rs"]
mod packs;
#[path = "plans/page.rs"]
mod page;
#[path = "plans/relate.rs"]
mod relate;
#[path = "plans/timetable.rs"]
mod timetable;

use page::{Form, Page};

/// "cannot", "may not", "is never", "doesn't".
#[rustfmt::skip]
const DENIED: &str = r"(?:must|may|might|can|could|should|is|are|was|were|has|have|do|does|did|will|be|been) (?:not|never|no longer)|cannot|[a-z]+n't";

type Tool = fn(Page, Form) -> Option<String>;

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let lower = task.to_ascii_lowercase();
    let any = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    let least = any(&[
        "short",
        "least",
        "minim",
        "smallest",
        "few",
        "how far",
        "how long",
        "quick",
        "fast",
        "earliest",
        "how little",
        "how soon",
        "cheap",
        "lowest",
        "at best",
    ]);
    let named = task.bytes().any(|b| b.is_ascii_uppercase());
    let counted = any(&["how many", "number of", "count"]);
    let priced = any(&[
        "cost", "cheap", "price", "spanning", "spen", "expens", "budget", "bill", "sum",
    ]);
    let timed = any(&["hour", "day", "week", "minute", "month", "second"]);
    // Each tool is tried only when its tell-tale words are present.
    let gates: [(bool, Tool); 8] = [
        (least && named && any(&[" to ", "between"]), nets::shortest),
        (least && named && priced, nets::spanning),
        (
            (least || any(&["critical", "length of"])) && timed,
            jobs::plan,
        ),
        (least || counted, packs::bins),
        (any(&["coin", "token", "stamp"]), packs::coins),
        (
            any(&["kg", "kilo", "gram", "tonne", "pound", "lb"]),
            packs::knapsack,
        ),
        (counted && lower.contains('('), moves::lattice),
        (least && lower.contains("fill"), moves::jugs),
    ];
    if !gates.iter().any(|(open, _)| *open) {
        return None;
    }
    let mut page = Page::new(task)?;
    let form = page::reply(&mut page)?;
    gates
        .iter()
        .filter(|(open, _)| *open)
        .find_map(|(_, tool)| tool(page.clone(), form.clone()))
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

#[cfg(test)]
#[path = "plans/altered.rs"]
mod altered;
#[cfg(test)]
#[path = "plans/fresh.rs"]
mod fresh;
#[cfg(test)]
#[path = "plans/reworded.rs"]
mod reworded;
#[cfg(test)]
#[path = "plans/tests.rs"]
mod tests;
