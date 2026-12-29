//! What a quoted statement claims, shared by the tool that sorts
//! truth-tellers from liars and the tool that finds a single culprit.

use super::text::{self, Lexicon, Line, Reader, Table};
use std::sync::LazyLock;

/// What a statement claims. People and statements are numbered from zero.
pub(super) enum Claim {
    /// The person is of the truthful kind (or, with `false`, the lying kind).
    Kind(usize, bool),
    /// The person did it.
    Did(usize),
    /// The statement at this index is true.
    True(usize),
    /// How many of the listed people are truthful lies in the range.
    Count(Vec<usize>, usize, usize),
    Not(Box<Claim>),
    All(Vec<Claim>),
    Any(Vec<Claim>),
    /// A spoken "or", which may or may not allow both sides at once.
    Or(Vec<Claim>),
}

impl Claim {
    pub(super) fn when(self, negated: bool) -> Claim {
        if negated {
            Claim::Not(Box::new(self))
        } else {
            self
        }
    }

    // `bits` holds the truthful people, or the true statements. With
    // `strict` a spoken "or" means exactly one side.
    pub(super) fn holds(&self, bits: u32, culprit: usize, strict: bool) -> bool {
        match self {
            Claim::Kind(who, honest) => (bits >> who & 1 == 1) == *honest,
            Claim::Did(who) => *who == culprit,
            Claim::True(at) => bits >> at & 1 == 1,
            Claim::Count(group, lo, hi) => {
                let honest = group.iter().filter(|who| bits >> **who & 1 == 1).count();
                (*lo..=*hi).contains(&honest)
            }
            Claim::Not(inner) => !inner.holds(bits, culprit, strict),
            Claim::All(list) => list.iter().all(|c| c.holds(bits, culprit, strict)),
            Claim::Any(list) => list.iter().any(|c| c.holds(bits, culprit, strict)),
            Claim::Or(list) => {
                let held = list
                    .iter()
                    .filter(|c| c.holds(bits, culprit, strict))
                    .count();
                if strict {
                    held == 1
                } else {
                    held >= 1
                }
            }
        }
    }
}

/// Words for reporting speech; outside the quotation nothing else may
/// stand next to the speaker's name.
pub(super) const SAYING: Table = &[(
    "says|said|say|claims|claimed|states|stated|declares|declared|replies|replied|adds|added|remarks|remarked|insists|insisted|announces|announced|asserts|asserted|answers|answered|responds|responded|tells you|then|:|,",
    "",
)];

static SAYS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[SAYING]));

/// The speaker of a line that quotes somebody, as a person's number.
pub(super) fn speaker(line: &Line, people: &[String]) -> Option<usize> {
    let reader = Reader {
        people,
        values: &[],
        extra: &[],
        lexicon: &SAYS,
    };
    reader
        .read(&line.words)
        .strip_prefix('@')
        .and_then(text::digit)
}

// "A and B" or "A or B" over claims, never a mixture of the two.
pub(super) fn joined(said: &str, atom: &dyn Fn(&str) -> Option<Claim>) -> Option<Claim> {
    fn walk(
        said: &str,
        word: &str,
        atom: &dyn Fn(&str) -> Option<Claim>,
        depth: usize,
    ) -> Option<Vec<Claim>> {
        let said = said.trim_matches([' ', ',', ';']);
        if let Some(claim) = atom(said) {
            return Some(vec![claim]);
        }
        for (at, _) in said.match_indices(word).take(6) {
            let (left, right) = (said.get(..at)?, said.get(at + word.len()..)?);
            if let (Some(first), true) = (atom(left.trim_matches([' ', ','])), depth > 0) {
                if let Some(mut rest) = walk(right, word, atom, depth - 1) {
                    rest.insert(0, first);
                    return Some(rest);
                }
            }
        }
        None
    }
    let said = said.trim_matches([' ', ',', ';']);
    if let Some(claim) = atom(said) {
        return Some(claim);
    }
    match (walk(said, " & ", atom, 3), walk(said, " or ", atom, 3)) {
        (Some(all), None) => Some(Claim::All(all)),
        (None, Some(any)) => Some(Claim::Or(any)),
        _ => None,
    }
}
