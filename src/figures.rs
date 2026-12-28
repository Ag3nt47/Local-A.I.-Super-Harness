//! Word problems solved by exact search over small systems, percentages, mixtures and ratios.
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

pub(super) fn solve(task: &str) -> Option<String> {
    let _ = task;
    None
}

#[cfg(test)]
#[path = "figures/tests.rs"]
mod tests;
