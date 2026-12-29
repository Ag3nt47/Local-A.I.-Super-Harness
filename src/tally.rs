//! Counting, number theory and probability by exact enumeration.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
/// The parts are joined, so shared fragments can be spliced in.
macro_rules! re {
    ($($part:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(concat!($($part),+)).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

/// A whole number: digits, digit groups with commas, or a word up to
/// ninety-nine.
macro_rules! num {
    () => {
        concat!(
            r"\b(?:\d{1,3}(?:,\d{3})+|\d+",
            r"|(?:twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety)",
            r"(?:-(?:one|two|three|four|five|six|seven|eight|nine))?",
            r"|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen",
            r"|zero|one|two|three|four|five|six|seven|eight|nine|ten)\b"
        )
    };
}

/// One decimal digit, as a character or a word.
macro_rules! digit {
    () => {
        r"\b(?:\d|zero|one|two|three|four|five|six|seven|eight|nine)\b"
    };
}

/// Numbers joined by commas and a closing "and", "or" or "nor".
macro_rules! list {
    () => {
        concat!(
            "(",
            num!(),
            "(?:, ",
            num!(),
            ")*(?:,? (?:and|or|nor) ",
            num!(),
            ")?)"
        )
    };
}

/// A property of a single number such as a digit or a digit sum.
macro_rules! test {
    () => {
        concat!(
            r"((?:divisible by|an? (?:whole )?multiple of|(?:greater|more|larger|bigger|higher",
            r"|less|smaller|lower|fewer) than|at least|at most|not|equal to|exactly) ",
            num!(),
            r"|an? (?:even|odd|prime|square|cube) number|even|odd|prime|a prime",
            r"|a (?:perfect )?(?:square|cube)|",
            num!(),
            ")"
        )
    };
}

/// A clause pattern: anchored at the start and ending where a joiner or the
/// end of the text follows, so a half-read clause never matches.
macro_rules! rule {
    ($($part:expr),+ $(,)?) => {
        re!("^(?:", $($part),+, r")(?P<end>)(?:$|[,;]| and | but )")
    };
}

#[path = "tally/chance.rs"]
mod chance;
#[path = "tally/clauses.rs"]
mod clauses;
#[path = "tally/codes.rs"]
mod codes;
#[path = "tally/cond.rs"]
mod cond;
#[path = "tally/dice.rs"]
mod dice;
#[path = "tally/ranges.rs"]
mod ranges;
#[path = "tally/residues.rs"]
mod residues;
#[path = "tally/rows.rs"]
mod rows;
#[path = "tally/text.rs"]
mod text;

/// A question with its reply sentence taken off.
struct Question<'a> {
    /// The sentences as written, for reading letters that stand for digits.
    raw: Vec<&'a str>,
    /// The same sentences in lower case.
    low: Vec<String>,
    reply: Option<text::Reply>,
}

pub(super) fn solve(task: &str) -> Option<String> {
    // A cheap test first: every family names one of these.
    const TOPICS: [&str; 6] = [
        "how many",
        "probability",
        "chance",
        "remainder",
        "digit",
        " mod ",
    ];
    if task.len() > 4096 || !task.is_ascii() {
        return None;
    }
    let lower = task.to_ascii_lowercase();
    if !TOPICS.iter().any(|topic| lower.contains(topic)) {
        return None;
    }
    let mut raw = text::sentences(task);
    let reply = match raw
        .last()
        .map(|last| text::reply(&last.to_ascii_lowercase()))
    {
        Some(Some(form)) => {
            raw.pop();
            Some(form)
        }
        _ => None,
    };
    if raw.is_empty() || raw.len() > 12 {
        return None;
    }
    let low = raw.iter().map(|s| s.to_ascii_lowercase()).collect();
    let question = Question { raw, low, reply };
    let tools: [fn(&Question) -> Option<String>; 8] = [
        ranges::solve,
        residues::together,
        residues::power,
        codes::hidden,
        codes::masked,
        chance::solve,
        dice::solve,
        rows::solve,
    ];
    tools.iter().find_map(|tool| tool(&question))
}

#[cfg(test)]
#[path = "tally/tests.rs"]
mod tests;
