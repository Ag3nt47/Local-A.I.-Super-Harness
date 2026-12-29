//! Row conditions written in words, such as "a rating of 4.5 or higher".

use super::exact::dec;
use super::text::{flag, same_word, tokens, Table};

#[derive(Clone, Copy)]
pub(super) enum Cmp {
    Ge,
    Le,
    Gt,
    Lt,
    Eq,
}

pub(super) enum Test {
    Flag { col: usize, want: bool },
    Number { col: usize, cmp: Cmp, bound: i128 },
}

impl Test {
    pub(super) fn holds(&self, row: &[&str]) -> Option<bool> {
        match *self {
            Test::Flag { col, want } => Some(flag(row.get(col)?)? == want),
            Test::Number { col, cmp, bound } => {
                let value = dec(row.get(col)?)?;
                Some(match cmp {
                    Cmp::Ge => value >= bound,
                    Cmp::Le => value <= bound,
                    Cmp::Gt => value > bound,
                    Cmp::Lt => value < bound,
                    Cmp::Eq => value == bound,
                })
            }
        }
    }
}

/// Finds the one bound a clause states and returns the clause without it.
fn bound(lower: &str) -> Option<(Cmp, i128, String)> {
    let forms = [
        (
            re!(r"(?-u)\b(\d+(?:\.\d+)?) or (?:higher|more|above|greater|better|over)\b"),
            Cmp::Ge,
        ),
        (
            re!(r"(?-u)\b(\d+(?:\.\d+)?) or (?:lower|fewer|less|below|under)\b"),
            Cmp::Le,
        ),
        (
            re!(
                r"(?-u)\b(?:at least|no (?:fewer|less|lower) than|not (?:fewer|less|lower) than|a minimum of) (\d+(?:\.\d+)?)\b"
            ),
            Cmp::Ge,
        ),
        (
            re!(
                r"(?-u)\b(?:at most|no (?:more|higher|greater) than|not (?:more|higher|greater) than|a maximum of) (\d+(?:\.\d+)?)\b"
            ),
            Cmp::Le,
        ),
        (
            re!(
                r"(?-u)\b(?:more than|over|above|greater than|higher than|exceeding) (\d+(?:\.\d+)?)\b"
            ),
            Cmp::Gt,
        ),
        (
            re!(r"(?-u)\b(?:fewer than|less than|under|below|lower than) (\d+(?:\.\d+)?)\b"),
            Cmp::Lt,
        ),
        (re!(r"(?-u)\bexactly (\d+(?:\.\d+)?)\b"), Cmp::Eq),
    ];
    for (pattern, cmp) in forms {
        if let Some(c) = pattern.captures(lower) {
            let all = c.get(0)?;
            let rest = format!(
                "{} {}",
                lower.get(..all.start()).unwrap_or(""),
                lower.get(all.end()..).unwrap_or("")
            );
            return Some((cmp, dec(c.get(1)?.as_str())?, rest));
        }
    }
    None
}

const FILLER: [&str; 34] = [
    "have", "has", "having", "had", "with", "a", "an", "the", "of", "who", "that", "which", "is",
    "are", "was", "were", "hold", "holds", "holding", "their", "its", "whose", "total", "number",
    "count", "do", "does", "did", "be", "been", "they", "it", "got", "get",
];
const DENIAL: [&str; 9] = [
    "not", "no", "never", "without", "lack", "lacks", "lacking", "don't", "doesn't",
];
const BARRED: [&str; 16] = [
    "than", "least", "most", "or", "and", "exactly", "between", "but", "except", "unless", "if",
    "either", "neither", "nor", "both", "only",
];

/// Finds the one column a phrase names, and whether the phrase denies it. Every
/// other word must be a joining word, except one loose noun straight after the
/// column name, as in "missed shifts" or "van licence".
pub(super) fn subject(
    text: &str,
    table: &Table,
    joining: &[&str],
    barred: &[&str],
) -> Option<(usize, bool)> {
    let words: Vec<&str> = tokens(text).collect();
    let (mut col, mut denied, mut loose, mut named, mut at) = (None, false, false, false, 0);
    while let Some(word) = words.get(at) {
        // A header may be several words long; the longest that fits here wins.
        let hit = (0..table.head.len())
            .filter_map(|i| {
                let parts: Vec<&str> = table.head.get(i)?.split(' ').collect();
                let fits = parts.iter().enumerate().all(|(k, part)| {
                    words.get(at + k).is_some_and(|w| {
                        if k + 1 == parts.len() {
                            same_word(part, w)
                        } else {
                            part == w
                        }
                    })
                });
                fits.then_some((parts.len(), i))
            })
            .max();
        if let Some((length, i)) = hit {
            if col.replace(i).is_some() {
                return None;
            }
            named = true;
            at += length;
            continue;
        }
        if barred.contains(word) {
            return None;
        } else if DENIAL.contains(word) {
            denied = true;
        } else if !joining.contains(word) {
            if !named || loose {
                return None;
            }
            loose = true;
        }
        named = false;
        at += 1;
    }
    Some((col?, denied))
}

/// Reads one condition against the table's columns.
pub(super) fn condition(clause: &str, table: &Table) -> Option<Test> {
    let lower = clause.to_ascii_lowercase();
    let (limit, rest) = match bound(&lower) {
        Some((cmp, value, rest)) => (Some((cmp, value)), rest),
        None => (None, lower),
    };
    if rest.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let (col, denied) = subject(&rest, table, &FILLER, &BARRED)?;
    match limit {
        Some((cmp, bound)) if !denied && table.is_number(col) && !table.is_flag(col) => {
            Some(Test::Number { col, cmp, bound })
        }
        None if table.is_flag(col) => Some(Test::Flag { col, want: !denied }),
        _ => None,
    }
}

/// Splits "a, b, and c" into separate conditions.
pub(super) fn clauses(text: &str) -> Vec<&str> {
    re!(r"(?i-u)\s*,\s*(?:and\s+)?|\s+and\s+")
        .split(text)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}
