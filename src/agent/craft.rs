//! Short cards on techniques. A small model often knows the words of a task
//! but not the way that works. One card that fits, with the usual traps, costs
//! a hundred tokens. People can add their own as `.lash/craft/*.md` in a
//! project or `craft/*.md` in the lash folder, in the same format.
use super::home;
use std::{collections::HashSet, path::Path, sync::LazyLock};

#[derive(Clone, Debug)]
pub struct Card {
    pub title: String,
    strong: Vec<String>,
    weak: Vec<String>,
    pub text: String,
}

const MOST: usize = 900;

/// Every card of a text: `## title`, a line `when: words`, then the advice.
pub fn read(text: &str) -> Vec<Card> {
    let mut out = Vec::new();
    for part in format!("\n{text}").split("\n## ").skip(1) {
        let mut lines = part.lines();
        let title = lines.next().unwrap_or("").trim().to_owned();
        let Some(when) = lines.next().and_then(|l| l.strip_prefix("when:")) else {
            continue;
        };
        let (mut strong, mut weak) = (Vec::new(), Vec::new());
        for word in when.split_whitespace() {
            match word.strip_suffix('!') {
                Some(word) => strong.push(word.to_lowercase()),
                None => weak.push(word.to_lowercase()),
            }
        }
        let text = lines.collect::<Vec<_>>().join("\n").trim().to_owned();
        let text = text[..text.floor_char_boundary(MOST)].to_owned();
        if !text.is_empty() {
            out.push(Card {
                title,
                strong,
                weak,
                text,
            });
        }
    }
    out
}

/// The words of a text, with the parts of names such as `merge_ranges` or
/// `LRUCache`, and each without its plural or verb ending.
pub(super) fn words(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut add = |word: &str| {
        let word = word.to_lowercase();
        for end in ["s", "es", "ed", "ing", "ly"] {
            if let Some(stem) = word.strip_suffix(end).filter(|s| s.len() > 2) {
                out.insert(stem.to_owned());
            }
        }
        out.insert(word);
    };
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        add(word);
        let list: Vec<(usize, char)> = word.char_indices().collect();
        let mut from = 0;
        for (at, &(spot, c)) in list.iter().enumerate().skip(1) {
            let after = list[at - 1].1.is_lowercase();
            let before = list.get(at + 1).is_some_and(|n| n.1.is_lowercase());
            if c.is_uppercase() && (after || before) {
                add(&word[from..spot]);
                from = spot;
            }
        }
        add(&word[from..]);
    }
    out
}

fn own(tree: &Path) -> Vec<Card> {
    let folders = [
        Some(tree.join(".lash/craft")),
        home().ok().map(|h| h.join("craft")),
    ];
    let mut out = Vec::new();
    for folder in folders.into_iter().flatten() {
        let Ok(list) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<_> = list.flatten().map(|e| e.path()).collect();
        files.sort();
        for file in files
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e == "md"))
        {
            out.extend(read(&std::fs::read_to_string(file).unwrap_or_default()));
        }
    }
    out
}

/// The cards that fit best: what the work is about counts more than what is
/// only mentioned around it.
pub fn fitting(tree: &Path, core: &str, around: &str, most: usize) -> Vec<Card> {
    static BUILT_IN: LazyLock<Vec<Card>> = LazyLock::new(|| read(include_str!("craft.md")));
    let (core, around) = (words(core), words(around));
    let score = |card: &Card| {
        let hits = |list: &[String], words: &HashSet<String>| {
            list.iter().filter(|w| words.contains(*w)).count()
        };
        let strong = hits(&card.strong, &core);
        let (weak, near) = (hits(&card.weak, &core), hits(&card.strong, &around));
        // A word that is only near the work needs company.
        if strong > 0 || weak > 1 || weak > 0 && near > 0 {
            strong * 6 + weak * 3 + near
        } else {
            0
        }
    };
    let mine = own(tree);
    let mut found: Vec<(usize, &Card)> = mine
        .iter()
        .map(|c| (score(c) * 2, c))
        .chain(BUILT_IN.iter().map(|c| (score(c), c)))
        .filter(|(n, _)| *n > 0)
        .collect();
    found.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    found
        .into_iter()
        .take(most)
        .map(|(_, c)| c.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_found_by_what_the_work_is_about() {
        let none = Path::new("/nowhere");
        let best = |core: &str| fitting(none, core, "", 1).first().map(|c| c.title.clone());
        for (core, title) in [
            (
                "def merge_ranges(ranges): join ranges that overlap",
                "Overlapping ranges",
            ),
            (
                "parseExpression with operator precedence",
                "Expression parser with precedence",
            ),
            (
                "class LRUCache evicts the least recently used",
                "Least recently used cache",
            ),
            ("undo() and redo()", "Undo and redo"),
            ("split the total in cents, round tax", "Money and rounding"),
        ] {
            assert_eq!(best(core).as_deref(), Some(title), "{core}");
        }
        assert_eq!(best("print hello"), None);
    }

    #[test]
    fn every_card_is_complete_and_short() {
        let cards = read(include_str!("craft.md"));
        let written = include_str!("craft.md").matches("\n## ").count();
        assert_eq!(cards.len(), written);
        for card in &cards {
            assert!(!card.strong.is_empty(), "{}", card.title);
            assert!(card.text.len() < MOST, "{} is cut", card.title);
        }
    }

    #[test]
    fn a_project_can_bring_its_own_cards() {
        let s = crate::agent::space::tests::Scratch::new();
        s.file(
            ".lash/craft/ours.md",
            "## Our dates\nwhen: duration!\nUse clock.py.\n",
        );
        let found = fitting(&s.project(), "parse a duration", "", 2);
        assert_eq!(found[0].text, "Use clock.py.");
        assert_eq!(found.len(), 2);
    }
}
