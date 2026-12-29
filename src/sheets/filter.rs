//! Row conditions written in words, such as "a rating of 4.5 or higher".

use super::exact::{count, dec, UNIT};
use super::lex::{Hit, Named, Sent};
use super::text::{flag, Table};

#[derive(Clone, Copy)]
pub(super) enum Cmp {
    Ge,
    Le,
    Gt,
    Lt,
    Eq,
}

#[derive(Clone)]
pub(super) enum Test {
    Flag { col: usize, want: bool },
    Number { col: usize, cmp: Cmp, bound: i128 },
}

impl Test {
    fn holds(&self, row: &[&str]) -> Option<bool> {
        match *self {
            Test::Flag { col, want } => Some(flag(row.get(col)?)? == want),
            Test::Number { col, cmp, bound } => {
                let value = dec(row.get(col)?)?;
                Some(compare(value, cmp, bound))
            }
        }
    }
}

pub(super) fn compare(value: i128, cmp: Cmp, bound: i128) -> bool {
    match cmp {
        Cmp::Ge => value >= bound,
        Cmp::Le => value <= bound,
        Cmp::Gt => value > bound,
        Cmp::Lt => value < bound,
        Cmp::Eq => value == bound,
    }
}

/// The conditions of one sentence, and whether rows that meet them stay or go.
#[derive(Clone)]
pub(super) struct Filter {
    tests: Vec<Test>,
    drop: bool,
}

impl Filter {
    /// Rows stay when they meet every condition, or go when they meet any.
    pub(super) fn keeps(&self, row: &[&str]) -> Option<bool> {
        let (mut all, mut any) = (true, false);
        for test in &self.tests {
            let holds = test.holds(row)?;
            all &= holds;
            any |= holds;
        }
        Some(if self.drop { !any } else { all })
    }
}

/// Takes every bound a sentence states: where it starts, how it compares, the figure.
pub(super) fn bounds(sent: &mut Sent) -> Option<Vec<(usize, Cmp, i128)>> {
    // The longer wordings come first so "no more than" is not read as "more than".
    let forms = [
        (
            re!(
                r"(?-u)\$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve) or (?:higher|more|above|greater|better|over|upwards?|up)\b"
            ),
            Cmp::Ge,
        ),
        (
            re!(
                r"(?-u)\$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve) or (?:lower|fewer|less|below|under|worse|down)\b"
            ),
            Cmp::Le,
        ),
        (
            re!(
                r"(?-u)\b(?:at least|no (?:fewer|less|lower) than|not (?:fewer|less|lower) than|a minimum of|minimum of) \$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b"
            ),
            Cmp::Ge,
        ),
        (
            re!(
                r"(?-u)\b(?:at most|no (?:more|higher|greater) than|not (?:more|higher|greater) than|a maximum of|maximum of|up to) \$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b"
            ),
            Cmp::Le,
        ),
        (
            re!(
                r"(?-u)\b(?:more than|over|above|greater than|higher than|exceeding|exceeds|in excess of) \$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b"
            ),
            Cmp::Gt,
        ),
        (
            re!(
                r"(?-u)\b(?:fewer than|less than|under|below|lower than|short of) \$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b"
            ),
            Cmp::Lt,
        ),
        (
            re!(
                r"(?-u)\bexactly \$?(\d+(?:\.\d+)?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b"
            ),
            Cmp::Eq,
        ),
    ];
    let mut out = Vec::new();
    for (pattern, cmp) in forms {
        for hit in sent.takes(pattern) {
            let figure = sent.low(&hit, 1);
            let value = match dec(figure) {
                Some(value) => value,
                None => count(figure)?.checked_mul(UNIT)?,
            };
            out.push((hit.from, cmp, value));
        }
    }
    Some(out)
}

const DENIAL: [&str; 9] = [
    "not", "no", "never", "without", "lack", "lacks", "lacking", "non", "neither",
];

/// Reads the conditions of a sentence about which rows stay. The sentence is cut
/// at commas and "and"; each part names one column, with a bound when it holds
/// figures. The first column may be named freely, as the word for a row.
pub(super) fn filter(sent: &mut Sent, table: &Table) -> Option<Filter> {
    if sent.ask {
        return None;
    }
    let drop = sent.takes(re!(
        r"(?-u)\b(?:drop\w*|remov\w+|exclud\w+|discard\w*|disqualif\w+|eliminat\w+|reject\w*|rule[ds]? out|leave out|left out|leaving out|omit\w*|ignor\w+|skip\w*|filter(?:ed)? out|screen(?:ed)? out|struck off|strike|set aside|disregard\w*|(?:do|does|are|is) not (?:count|qualify|counted|eligible|considered|used|included))\b"
    ));
    let keep = sent.takes(re!(
        r"(?-u)\b(?:only (?:if|when)|keep|kept|only|stays?|remains?|qualif\w+|eligible|must|needs?|requires?|required|shortlist\w*|consider\w*|includ\w+|use|retain\w*|select\w*|counts?|counted)\b"
    ));
    // "Must be ignored": beside a word for leaving out, a modal says nothing.
    let modal = |hit: &Hit| {
        matches!(
            sent.low(hit, 0),
            "must" | "need" | "needs" | "require" | "requires" | "required"
        )
    };
    let keep: Vec<&Hit> = keep
        .iter()
        .filter(|h| drop.is_empty() || !modal(h))
        .collect();
    let drop = match (drop.is_empty(), keep.is_empty()) {
        (false, true) => true,
        (true, false) => false,
        _ => return None,
    };
    let limits = bounds(sent)?;
    let cols: Vec<Named> = sent.columns(table);
    // Where each part ends: a comma, or the word "and"; "or" when rows are left out.
    let mut cuts: Vec<usize> = sent
        .text()
        .bytes()
        .enumerate()
        .filter(|(_, b)| *b == b',')
        .map(|(i, _)| i)
        .collect();
    let (ands, ors) = (sent.find(&["and"]), sent.find(&["or"]));
    cuts.extend(ands.iter().map(|&i| sent.at(i)));
    if drop {
        cuts.extend(ors.iter().map(|&i| sent.at(i)));
    }
    cuts.push(sent.text().len());
    cuts.sort_unstable();
    for named in cols.iter().filter(|n| n.col == 0) {
        sent.mark_named(named);
    }
    let mut tests = Vec::new();
    let mut start = 0;
    for end in cuts {
        let begin = start;
        let inside = |place: usize| (start..end).contains(&place);
        let here: Vec<&Named> = cols
            .iter()
            .filter(|n| n.col != 0 && inside(sent.at(n.first)))
            .collect();
        let limit: Vec<&(usize, Cmp, i128)> = limits.iter().filter(|l| inside(l.0)).collect();
        let denials: Vec<usize> = (0..sent.len())
            .filter(|&i| {
                let word = sent.word(i);
                sent.free(i)
                    && inside(sent.at(i))
                    && (DENIAL.contains(&word) || word.ends_with("n't"))
            })
            .collect();
        // Words the reading does not account for. A few are the nouns of the
        // sentence; more than that could be a condition that went unread.
        let spare = |from: usize, to: usize| {
            (0..sent.len())
                .filter(|&i| {
                    sent.free(i)
                        && (from..to).contains(&sent.at(i))
                        && !PLAIN.contains(&sent.word(i))
                        && !DENIAL.contains(&sent.word(i))
                })
                .count()
        };
        start = end;
        match (&here[..], &limit[..]) {
            ([], []) => {
                // Only the opening words may hold the noun for a row; anything
                // else here would be a condition in words that were not read.
                if spare(begin, end) > usize::from(begin == 0) {
                    return None;
                }
            }
            ([named], []) if table.is_flag(named.col) && denials.len() <= 1 => {
                if !few(&spare, begin, end, named, sent) {
                    return None;
                }
                tests.push(Test::Flag {
                    col: named.col,
                    want: denials.is_empty(),
                });
                for i in denials {
                    sent.mark_words(i, i + 1);
                }
            }
            ([named], [(_, cmp, bound)])
                if table.is_number(named.col)
                    && !table.is_flag(named.col)
                    && denials.is_empty() =>
            {
                if !sent.plainly(named) || !few(&spare, begin, end, named, sent) {
                    return None;
                }
                tests.push(Test::Number {
                    col: named.col,
                    cmp: *cmp,
                    bound: *bound,
                });
            }
            _ => return None,
        }
    }
    for named in &cols {
        sent.mark_named(named);
    }
    // Leaving rows out on several grounds needs "or" between them to be clear.
    // Keeping rows on one ground "or" another is not read here.
    // "anyone who A, and anyone who B" names two groups, which is as clear.
    let regroups = |i: &usize| {
        matches!(
            sent.word(i + 1),
            "anyone" | "anybody" | "those" | "everyone" | "everybody" | "any" | "all" | "whoever"
        )
    };
    let unclear = if drop {
        let by_or = !ors.is_empty() && ands.is_empty();
        let by_group = ors.is_empty() && !ands.is_empty() && ands.iter().all(regroups);
        tests.len() > 1 && !by_or && !by_group
    } else {
        !ors.is_empty()
    };
    if tests.is_empty() || unclear || !sent.clean(&["also", "both"], &[]) {
        return None;
    }
    Some(Filter { tests, drop })
}

/// Joining words that say nothing by themselves.
const PLAIN: [&str; 49] = [
    "a",
    "an",
    "the",
    "to",
    "who",
    "that",
    "which",
    "whose",
    "with",
    "of",
    "for",
    "on",
    "in",
    "at",
    "is",
    "are",
    "was",
    "were",
    "be",
    "been",
    "have",
    "has",
    "had",
    "having",
    "hold",
    "holds",
    "their",
    "its",
    "his",
    "her",
    "they",
    "it",
    "list",
    "shortlist",
    "and",
    "or",
    "these",
    "those",
    "all",
    "any",
    "anyone",
    "by",
    "as",
    "from",
    "each",
    "every",
    "anybody",
    "everyone",
    "whoever",
];

/// At most one spare word before the column's name and one after it. The
/// opening part may hold one more, the noun for a row.
fn few(
    spare: &dyn Fn(usize, usize) -> usize,
    begin: usize,
    end: usize,
    named: &Named,
    sent: &Sent,
) -> bool {
    spare(begin, sent.at(named.first)) <= 1 + usize::from(begin == 0)
        && spare(sent.at(named.end), end) <= 1
}
