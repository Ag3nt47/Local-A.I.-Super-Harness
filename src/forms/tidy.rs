//! Evening out how a line of the rules is written before it is read:
//! formal and careless spellings of words whose meaning is not in doubt.

use super::Doc;

const DAYS: &str = "monday tuesday wednesday thursday friday saturday sunday";
const MONTHS: &str = "january february april june july august september october november december";

/// The usual spelling of one word, or None when it is left as it is. An
/// empty string drops the word.
fn usual(word: &str, next: &str) -> Option<String> {
    let capital = |word: &str| {
        let mut chars = word.chars();
        chars
            .next()
            .map(|c| c.to_ascii_uppercase().to_string() + chars.as_str())
    };
    match word {
        // "Shall be left out" orders no more than "is left out" does.
        "shall" => Some(String::new()),
        "json" => Some("JSON".to_string()),
        "pls" | "plz" => Some("please".to_string()),
        // Two months are words of their own.
        "march" | "may" if next == "has" || next.starts_with(|c: char| c.is_ascii_digit()) => {
            capital(word)
        }
        _ => {
            let one = word.strip_suffix('s').unwrap_or(word);
            let named = |list: &str| list.split(' ').any(|name| name == word || name == one);
            (named(DAYS) || named(MONTHS))
                .then(|| capital(word))
                .flatten()
        }
    }
}

/// A line of the rules in the usual spelling. A line with a part in
/// braces may be a template, whose words are the reply's own.
fn line(text: &str) -> String {
    if text.contains('{') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let word = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        if word == 0 {
            let gap = rest
                .find(|c: char| c.is_ascii_alphabetic())
                .unwrap_or(rest.len());
            out.push_str(rest.get(..gap).unwrap_or(""));
            rest = rest.get(gap..).unwrap_or("");
            continue;
        }
        let (said, after) = (
            rest.get(..word).unwrap_or(""),
            rest.get(word..).unwrap_or(""),
        );
        match usual(said, after.trim_start().split(' ').next().unwrap_or("")) {
            Some(new) if new.is_empty() => {
                rest = after.strip_prefix(' ').unwrap_or(after);
                continue;
            }
            Some(new) => out.push_str(&new),
            None => out.push_str(said),
        }
        rest = after;
    }
    out
}

/// The prose of a question in the usual spelling, block by block.
pub(super) fn prose(doc: &Doc) -> Vec<Vec<String>> {
    doc.prose
        .iter()
        .map(|block| block.iter().map(|text| line(text)).collect())
        .collect()
}
