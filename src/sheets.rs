//! Rule-based calculations over small inline tables.
//! A reader starts from what its problem must hold: the tables, the figures
//! with their units, the words that fix each rule and the reply form. Every
//! figure must be used, and every sentence must be read as a rule or be known
//! to say nothing about the sums; otherwise the question is left alone.

/// A lazily compiled pattern that start-up preparation can compile early.
#[allow(unused_macros)]
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "sheets/cover.rs"]
mod cover;
#[path = "sheets/cues.rs"]
mod cues;
#[path = "sheets/dedupe.rs"]
mod dedupe;
#[path = "sheets/dedupe_rules.rs"]
mod dedupe_rules;
#[path = "sheets/deny.rs"]
mod deny;
#[path = "sheets/exact.rs"]
mod exact;
#[path = "sheets/guard.rs"]
mod guard;
#[path = "sheets/guard_words.rs"]
mod guard_words;
#[path = "sheets/idioms.rs"]
mod idioms;
#[path = "sheets/join.rs"]
mod join;
#[path = "sheets/join_states.rs"]
mod join_states;
#[path = "sheets/late.rs"]
mod late;
#[path = "sheets/mean.rs"]
mod mean;
#[path = "sheets/page.rs"]
mod page;
#[path = "sheets/prorate.rs"]
mod prorate;
#[path = "sheets/prose.rs"]
mod prose;
#[path = "sheets/rank.rs"]
mod rank;
#[path = "sheets/rank_rules.rs"]
mod rank_rules;
#[path = "sheets/sent.rs"]
mod sent;
#[path = "sheets/ship.rs"]
mod ship;
#[path = "sheets/ship_rules.rs"]
mod ship_rules;
#[path = "sheets/stock.rs"]
mod stock;
#[path = "sheets/stock_log.rs"]
mod stock_log;
#[path = "sheets/talk.rs"]
mod talk;
#[path = "sheets/tiers.rs"]
mod tiers;
#[path = "sheets/tiers_steps.rs"]
mod tiers_steps;
#[path = "sheets/words.rs"]
mod words;

use cues::{bound, head_count, json_reply, leaves_out, plain_money, refs, totalled, Cmp, COMMON};
use exact::UNIT;
use page::{flag, Grid, Page};
use prose::{prose_from, prose_of, Prose};
use sent::{names, same, spots, Kind, Num, Sent};

pub(super) fn solve(task: &str) -> Option<String> {
    // Every question here is wording around rows of data.
    if task.len() > 4096 || !task.contains('\n') {
        return None;
    }
    let task = page::ascii(task)?;
    let page = Page::read(task.as_ref())?;
    match page.grids.len() {
        0 => cover::solve(&page).or_else(|| stock::solve(&page)),
        1 => mean::solve(&page)
            .or_else(|| tiers::solve(&page))
            .or_else(|| late::solve(&page))
            .or_else(|| prorate::solve(&page))
            .or_else(|| dedupe::solve(&page))
            .or_else(|| rank::solve(&page))
            .or_else(|| ship::solve(&page)),
        3 => join::solve(&page),
        _ => None,
    }
}

#[cfg(test)]
#[path = "sheets/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "sheets/tests2.rs"]
mod tests2;
#[cfg(test)]
#[path = "sheets/tests3.rs"]
mod tests3;
#[cfg(test)]
#[path = "sheets/tests4.rs"]
mod tests4;
