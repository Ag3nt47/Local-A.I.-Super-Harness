//! The clocks a problem speaks of, and the words used about them.

use super::common::Q;
use super::read::{Kind, Line, EVERYDAY};

/// Roles: `+` gains, `-` loses, `r` shows, `T` the true time, and the part
/// of the day a reading is said to fall in (`m`, `p`, `e`).
pub(super) const ROLES: &[(&str, char)] = &[
    ("gains", '+'),
    ("gaining", '+'),
    ("gain", '+'),
    ("fast", '+'),
    ("loses", '-'),
    ("losing", '-'),
    ("lose", '-'),
    ("slow", '-'),
    ("shows", 'r'),
    ("show", 'r'),
    ("showing", 'r'),
    ("reads", 'r'),
    ("read", 'r'),
    ("reading", 'r'),
    ("displays", 'r'),
    ("display", 'r'),
    ("indicates", 'r'),
    ("says", 'r'),
    ("the correct time", 'T'),
    ("the true time", 'T'),
    ("the real time", 'T'),
    ("the actual time", 'T'),
    ("the right time", 'T'),
    ("correct time", 'T'),
    ("true time", 'T'),
    ("real time", 'T'),
    ("actual time", 'T'),
    ("that morning", 'm'),
    ("that afternoon", 'p'),
    ("that evening", 'e'),
    ("that night", 'e'),
    ("that same day", ' '),
    ("the same day", ' '),
    ("that day", ' '),
    ("same day", ' '),
    ("from then on", ' '),
    ("from that moment on", ' '),
    ("after that", ' '),
    ("after which", ' '),
    ("thereafter", ' '),
    ("as before", ' '),
    ("first", ' '),
];

pub(super) const ASSUMED: &[&str] = &[
    "steady", "constant", "uniform", "steadily", "evenly", "rate", "rates", "pace",
];

/// Words that would tie a rate to the clock's own face, or ask for an error
/// rather than a reading.
pub(super) const UNSOUND: &[&str] = &[
    "own",
    "face",
    "dial",
    "indicated",
    "shown",
    "displayed",
    "behind",
    "ahead",
    "apart",
    "error",
    "wrong",
    "off",
    "stopped",
    "stops",
    "broken",
];

pub(super) struct Dial {
    /// The label ("p") or the describing word ("kitchen"); empty for a
    /// clock that has neither.
    pub(super) name: String,
    pub(super) label: bool,
    /// Minutes shown per true minute.
    pub(super) pace: Option<Q>,
    pub(super) gains: bool,
    /// What it showed, and the true time, when last set right.
    pub(super) shown: Q,
    pub(super) set: Q,
}

pub(super) const CASES: [&str; 3] = ["clock", "watch", "timepiece"];

/// A word for a clock: "clock", "wristwatch", "alarm-clock".
pub(super) fn case(word: &str) -> bool {
    let compound = word.len() > 5 && (word.ends_with("clock") || word.ends_with("watch"));
    CASES.contains(&word) || compound
}

/// The clocks of the problem, from "clock P", "the hall clock" or a bare label.
pub(super) fn dials(lines: &[Line]) -> Vec<Dial> {
    let mut names: Vec<(String, bool)> = Vec::new();
    let mut add = |name: &str, label: bool| {
        if !names.iter().any(|n| n.0 == name) {
            names.push((name.to_string(), label));
        }
    };
    let mut lone = false;
    for line in lines {
        for (i, tok) in line.toks.iter().enumerate() {
            let text = tok.text.as_str();
            let label = |at: usize| {
                let next = line.toks.get(at)?;
                let digits = matches!(next.kind, Kind::Num(_))
                    && next.text.bytes().all(|b| b.is_ascii_digit());
                ((next.word() && next.cap && next.text.len() <= 3) || digits)
                    .then_some(next.text.as_str())
            };
            if case(text) {
                if let Some(found) = label(i + 1) {
                    add(found, true);
                    continue;
                }
                let before = i.checked_sub(1).and_then(|p| line.toks.get(p));
                let plain = |t: &&super::read::Tok| {
                    let word = t.text.as_str();
                    t.word()
                        && !t.proper()
                        && !EVERYDAY.contains(&word)
                        && !super::read::risky(word)
                        && !matches!(
                            word,
                            "each"
                                | "either"
                                | "other"
                                | "correct"
                                | "accurate"
                                | "same"
                                | "slow"
                                | "fast"
                                | "every"
                                | "any"
                                | "no"
                                | "neither"
                                | "another"
                                | "only"
                                | "second"
                                | "faulty"
                                | "reset"
                                | "set"
                                | "which"
                                | "whichever"
                        )
                };
                match before.filter(plain) {
                    Some(word) => add(&word.text, false),
                    None => lone = true,
                }
            } else if matches!(text, "clocks" | "watches" | "timepieces") {
                let mut at = i + 1;
                while let Some(found) = label(at) {
                    add(found, true);
                    at += 1 + usize::from(line.text(at + 1) == "and");
                }
            } else if tok.word() && tok.proper() && text.len() == 1 {
                add(text, true);
            }
        }
    }
    if names.is_empty() && lone {
        names.push((String::new(), false));
    }
    names
        .into_iter()
        .map(|(name, label)| Dial {
            name,
            label,
            pace: None,
            gains: false,
            shown: Q::ZERO,
            set: Q::ZERO,
        })
        .collect()
}
