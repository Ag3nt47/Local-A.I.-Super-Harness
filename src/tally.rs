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
#[path = "tally/draws.rs"]
mod draws;
#[path = "tally/masks.rs"]
mod masks;
#[path = "tally/powers.rs"]
mod powers;
#[path = "tally/ranges.rs"]
mod ranges;
#[path = "tally/residues.rs"]
mod residues;
#[path = "tally/rolls.rs"]
mod rolls;
#[path = "tally/rowrules.rs"]
mod rowrules;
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
    const TOPICS: [&str; 9] = [
        "how many",
        "count",
        "probability",
        "chance",
        "remainder",
        "digit",
        " mod ",
        "modulo",
        "number of",
    ];
    if task.len() > 4096 {
        return None;
    }
    let lower = task.to_ascii_lowercase();
    if !TOPICS.iter().any(|topic| lower.contains(topic)) {
        return None;
    }
    let task = text::fold(task)?;
    let mut raw = text::sentences(&task);
    // The closing sentences may say how to reply; two of them must agree.
    let mut reply = None;
    for _ in 0..2 {
        let Some(form) = raw
            .last()
            .and_then(|last| text::reply(&last.to_ascii_lowercase()))
        else {
            break;
        };
        if reply.is_some_and(|earlier| earlier != form) {
            return None;
        }
        reply = Some(form);
        raw.pop();
    }
    // The question itself may end by saying how to reply: "..., as a
    // reduced fraction".
    if let Some((head, tail)) = raw.last().and_then(|last| last.rsplit_once(", ")) {
        let tail = tail.to_ascii_lowercase();
        let leads = ["as ", "giving ", "expressed ", "written ", "in ", "to "];
        let form = leads
            .iter()
            .any(|lead| tail.starts_with(lead))
            .then(|| text::reply(&format!("give it {tail}")))
            .flatten();
        if let Some(form) = form {
            if reply.is_some_and(|earlier| earlier != form) {
                return None;
            }
            reply = Some(form);
            raw.pop();
            raw.push(head);
        }
    }
    if raw.is_empty() || raw.len() > 12 {
        return None;
    }
    let low = raw.iter().map(|s| s.to_ascii_lowercase()).collect();
    let question = Question { raw, low, reply };
    let tools: [fn(&Question) -> Option<String>; 8] = [
        ranges::solve,
        residues::together,
        powers::power,
        codes::hidden,
        masks::masked,
        draws::solve,
        rolls::solve,
        rows::solve,
    ];
    tools.iter().find_map(|tool| tool(&question))
}

#[cfg(test)]
#[path = "tally/tests.rs"]
mod tests;
