//! Deduction puzzles solved by exhaustive search with a uniqueness check.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
/// Several literal pieces are joined, so shared sub-patterns can be reused.
macro_rules! re {
    ($($piece:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(concat!($($piece),+)).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "deduce/claim.rs"]
mod claim;
#[path = "deduce/clause.rs"]
mod clause;
#[path = "deduce/culprit.rs"]
mod culprit;
#[path = "deduce/grid.rs"]
mod grid;
#[path = "deduce/league.rs"]
mod league;
#[path = "deduce/race.rs"]
mod race;
#[path = "deduce/ring.rs"]
mod ring;
#[path = "deduce/row.rs"]
mod row;
#[path = "deduce/row_clue.rs"]
mod row_clue;
#[path = "deduce/text.rs"]
mod text;
#[path = "deduce/truth.rs"]
mod truth;
#[path = "deduce/words.rs"]
mod words;
#[path = "deduce/world.rs"]
mod world;

type Tool = fn(&[text::Sentence]) -> Option<String>;

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 {
        return None;
    }
    let has = |word: &str| task.contains(word);
    // Each tool is tried only when its tell-tale words are present.
    let gates: [(bool, Tool); 7] = [
        (
            has("numbered") || has("labelled") || has("labeled"),
            row::solve,
        ),
        (
            has(" different") || has(" distinct") || has(" same ") || has(" unique"),
            grid::solve,
        ),
        (
            has(" point") && (has(" draw") || has(" tie") || has(" level")),
            league::solve,
        ),
        (has("\""), truth::kinds),
        (has("\""), culprit::solve),
        (
            has(" table") || has("circle") || has("clockwise") || has(" ring") || has(" round "),
            ring::solve,
        ),
        (
            has(" ahead ")
                || has(" behind ")
                || has("finish")
                || has(" before ")
                || has(" place")
                || has(" race")
                || has(" beat"),
            race::solve,
        ),
    ];
    if !gates.iter().any(|(open, _)| *open) {
        return None;
    }
    // Typeset dashes and quotes are read as their plain forms. Symbols
    // the tools use internally must not come from the prompt itself.
    let mut plain = String::with_capacity(task.len());
    for letter in task.chars() {
        match letter {
            '\u{2014}' | '\u{2013}' => plain.push_str(" - "),
            '\u{201c}' | '\u{201d}' => plain.push('"'),
            '\u{2018}' | '\u{2019}' => plain.push('\''),
            '@' | '#' | '\\' | '<' | '>' | '=' | '&' | '%' | '~' | '$' | '|' | '^' => return None,
            _ if letter.is_ascii() => plain.push(letter),
            _ => return None,
        }
    }
    let flat = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let sentences = text::sentences(&flat)?;
    if sentences.len() < 2 || sentences.len() > 24 {
        return None;
    }
    gates
        .iter()
        .filter(|(open, _)| *open)
        .find_map(|(_, tool)| tool(&sentences))
}

#[cfg(test)]
#[path = "deduce/reworded.rs"]
mod reworded;
#[cfg(test)]
#[path = "deduce/tests.rs"]
mod tests;
