//! Lookup in word lists that are written as one text, words parted by spaces.
//!
//! Splitting a long list again for every word took a large share of the time
//! to read a question. Each list is indexed when it is first used.
use std::{
    collections::{HashMap, HashSet},
    sync::{PoisonError, RwLock},
};

type Index = &'static HashSet<&'static str>;

/// Whether `word` is one of the words of `list`.
pub(super) fn has(list: &'static str, word: &str) -> bool {
    // A short list is searched faster than its index is found.
    if list.len() < 48 {
        return list.split_ascii_whitespace().any(|entry| entry == word);
    }
    index(list).contains(word)
}

fn index(list: &'static str) -> Index {
    // A constant text never moves, so its place and length identify it.
    static ALL: RwLock<Option<HashMap<(usize, usize), Index>>> = RwLock::new(None);
    let key = (list.as_ptr() as usize, list.len());
    let known = ALL.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = known.as_ref().and_then(|all| all.get(&key)) {
        return found;
    }
    drop(known);
    let mut all = ALL.write().unwrap_or_else(PoisonError::into_inner);
    all.get_or_insert_default()
        .entry(key)
        .or_insert_with(|| Box::leak(Box::new(list.split_ascii_whitespace().collect())))
}

/// Whether two words can be forms of one word at all. Every form keeps the
/// first letter, except of words of a single letter.
pub(super) fn may_match(a: &str, b: &str) -> bool {
    a.len() < 2 || b.len() < 2 || a.as_bytes()[0] == b.as_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_indexed_list_finds_what_a_search_finds() {
        const LONG: &str =
            "over left off round only missing lost added changed gone went goes away \
            pay pays paid charged";
        for word in [
            "over", "charged", "paid", "ove", "left off", "", "away", "Paid",
        ] {
            let found = LONG.split_ascii_whitespace().any(|w| w == word);
            assert_eq!(has(LONG, word), found, "{word}");
            assert_eq!(has("over left", word), ["over", "left"].contains(&word));
        }
    }
}
