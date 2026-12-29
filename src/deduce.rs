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

/// The opening of a reply instruction: "Reply with only", "Give just" ...
macro_rules! say {
    () => {
        "^(?:reply|answer|respond|give|return|state)(?: with)? (?:only |just )?"
    };
}

/// A written list of capitalised names: "Ann, Bo and Cy".
macro_rules! names {
    () => {
        "((?:[A-Z][a-z]+, )*[A-Z][a-z]+,? and [A-Z][a-z]+)"
    };
}

/// The same list set apart by dashes or brackets after a group noun.
macro_rules! aside {
    () => {
        concat!(r" (?:- |\()", names!(), r"(?: -|\))")
    };
}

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
#[path = "deduce/text.rs"]
mod text;
#[path = "deduce/truth.rs"]
mod truth;
#[path = "deduce/world.rs"]
mod world;

type Tool = fn(&[text::Sentence]) -> Option<String>;

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.is_ascii() {
        return None;
    }
    let has = |word: &str| task.contains(word);
    // Each tool is tried only when its tell-tale words are present.
    let gates: [(bool, Tool); 7] = [
        (has("\"") && has(" either a"), truth::kinds),
        (has("\"") && has("ne of "), culprit::solve),
        (has(" different ") && has(" each "), grid::solve),
        (has(" numbered 1 to ") && has(" left to right"), row::solve),
        (has(" ties"), race::solve),
        (has(" table"), ring::solve),
        (has(" played ") && has(" once"), league::solve),
    ];
    if !gates.iter().any(|(open, _)| *open) {
        return None;
    }
    // Tokens the tools use internally must not come from the prompt itself.
    if task.contains(['@', '#', '\\']) {
        return None;
    }
    let flat = task.split_whitespace().collect::<Vec<_>>().join(" ");
    let sentences = text::sentences(&flat)?;
    if sentences.len() < 3 || sentences.len() > 24 {
        return None;
    }
    gates
        .iter()
        .filter(|(open, _)| *open)
        .find_map(|(_, tool)| tool(&sentences))
}

#[cfg(test)]
#[path = "deduce/tests.rs"]
mod tests;
