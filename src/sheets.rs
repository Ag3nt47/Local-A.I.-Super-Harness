//! Rule-based calculations over small inline tables.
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

#[path = "sheets/cover.rs"]
mod cover;
#[path = "sheets/dedupe.rs"]
mod dedupe;
#[path = "sheets/exact.rs"]
mod exact;
#[path = "sheets/filter.rs"]
mod filter;
#[path = "sheets/join.rs"]
mod join;
#[path = "sheets/late.rs"]
mod late;
#[path = "sheets/lex.rs"]
mod lex;
#[path = "sheets/mean.rs"]
mod mean;
#[path = "sheets/prorate.rs"]
mod prorate;
#[path = "sheets/rank.rs"]
mod rank;
#[path = "sheets/ship.rs"]
mod ship;
#[path = "sheets/stock.rs"]
mod stock;
#[path = "sheets/text.rs"]
mod text;
#[path = "sheets/tiers.rs"]
mod tiers;

pub(super) fn solve(task: &str) -> Option<String> {
    // Every question here is prose, a blank line, then rows of data.
    if task.len() > 4096 || !task.is_ascii() || !(task.contains("\n\n") || task.contains("\n\r\n"))
    {
        return None;
    }
    let doc = text::Doc::read(task)?;
    let tools = [
        join::solve,
        rank::solve,
        mean::solve,
        cover::solve,
        tiers::solve,
        ship::solve,
        late::solve,
        prorate::solve,
        stock::solve,
        dedupe::solve,
    ];
    tools.iter().find_map(|tool| tool(task, &doc))
}

#[cfg(test)]
#[path = "sheets/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "sheets/tests2.rs"]
mod tests2;
