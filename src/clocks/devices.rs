//! The devices of a filling question: what they are called and how a
//! sentence mentions them.

use super::read::{Found, Kind, Line, Tok, Val, EVERYDAY};

/// Roles in a sentence about switching: `1` on, `0` off, `E` empty, `F` full,
/// `O` "at all other times", `u` until, `!` not.
pub(super) const SWITCH: &[(&str, char)] = &[
    ("starts filling", ' '),
    ("begins filling", ' '),
    ("starts to fill", ' '),
    ("begins to fill", ' '),
    ("turned on", '1'),
    ("switched on", '1'),
    ("turned back on", '1'),
    ("switched back on", '1'),
    ("on", '1'),
    ("open", '1'),
    ("opened", '1'),
    ("opens", '1'),
    ("reopened", '1'),
    ("running", '1'),
    ("started", '1'),
    ("starts", '1'),
    ("restarted", '1'),
    ("flowing", '1'),
    ("turns on", '1'),
    ("comes on", '1'),
    ("turned off", '0'),
    ("switched off", '0'),
    ("shut off", '0'),
    ("off", '0'),
    ("shut", '0'),
    ("closed", '0'),
    ("closes", '0'),
    ("stopped", '0'),
    ("stops", '0'),
    ("turns off", '0'),
    ("empty", 'E'),
    ("starts empty", 'E'),
    ("starts out empty", 'E'),
    ("begins empty", 'E'),
    ("full", 'F'),
    ("fills", 'F'),
    ("fill up", 'F'),
    ("fills up", 'F'),
    ("filled", 'F'),
    ("at all other times", 'O'),
    ("at every other time", 'O'),
    ("at any other time", 'O'),
    ("all other times", 'O'),
    ("the rest of the time", 'O'),
    ("otherwise", 'O'),
    ("until", 'u'),
    ("till", 'u'),
    ("before", 'u'),
    ("not", '!'),
    ("never", '!'),
    ("from then on", ' '),
    ("after that", ' '),
    ("from that moment on", ' '),
    ("on its own", ' '),
    ("first", ' '),
];

/// Words of a rate sentence that never name a device.
pub(super) const RATE_WORDS: &[&str] = &[
    "alone",
    "own",
    "itself",
    "would",
    "could",
    "can",
    "take",
    "takes",
    "need",
    "needs",
    "require",
    "requires",
    "if",
    "when",
    "while",
    "with",
    "off",
    "on",
    "open",
    "shut",
    "closed",
    "empty",
    "full",
    "fill",
    "fills",
    "completely",
    "only",
    "running",
    "turned",
    "switched",
    "opened",
    "other",
    "others",
    "hours",
    "minutes",
    "long",
    "rate",
    "rates",
    "steady",
    "constant",
    "flow",
    "flows",
    "water",
    "single-handed",
    "unaided",
    "each",
    "every",
    "not",
    "no",
    "is",
    "then",
    "kept",
    "stays",
    "stay",
    "started",
    "starts",
    "stopped",
    "stops",
    "another",
    "same",
    "until",
    "before",
    "after",
    "neither",
    "either",
    "none",
    "any",
];

pub(super) const ASSUMED: &[&str] = &[
    "constant",
    "steady",
    "uniform",
    "fixed",
    "add",
    "adds",
    "combine",
    "combines",
    "additive",
    "subtract",
    "unchanging",
    "evenly",
];

pub(super) struct Devices {
    /// The words of each device's name, a label last when it has one.
    pub(super) names: Vec<Vec<String>>,
    pub(super) vessel: String,
}

pub(super) fn single(word: &str) -> &str {
    word.strip_suffix('s').unwrap_or(word)
}

/// Whether the word is "fill", "empty" or "drain" used as a verb: +1 fills.
pub(super) fn flow_verb(line: &Line, at: usize) -> Option<bool> {
    let helped = matches!(
        line.before(at),
        "would" | "could" | "can" | "will" | "to" | "should" | "might" | "must" | "and" | "then"
    );
    let named = matches!(
        line.before(at),
        "the" | "both" | "all" | "two" | "three" | "of" | "these" | "those" | "other" | "a"
    );
    match line.text(at) {
        "fill" | "fills" | "refill" | "refills" => Some(true),
        "empty" | "drain" if helped => Some(false),
        "empties" => Some(false),
        // "Lets a full tank run dry".
        "run" | "runs" if matches!(line.text(at + 1), "dry" | "empty") => Some(false),
        // "Emptied the full pond", not "was emptied".
        "filled" | "emptied" | "drained" => {
            let passive = matches!(
                line.before(at),
                "is" | "are" | "was" | "were" | "be" | "been" | "and" | "half"
            );
            let object = matches!(line.text(at + 1), "the" | "a" | "an" | "it");
            (!passive && object).then_some(line.text(at) == "filled")
        }
        "drains" if !named => Some(false),
        _ => None,
    }
}

impl Devices {
    fn members(&self, word: &str) -> Vec<usize> {
        let has = |name: &Vec<String>| name.iter().any(|w| w == word || w == single(word));
        // A label such as "A" or "2" does not name its device by itself.
        let number = super::common::count(word).is_some();
        if word.len() < 2 || number || word.bytes().all(|b| b.is_ascii_digit()) {
            return Vec::new();
        }
        (0..self.names.len())
            .filter(|i| self.names.get(*i).is_some_and(has))
            .collect()
    }

    /// A device (`D`), a group (`G`), a denied group (`Z`, "neither pipe") or
    /// an unclear mention (`?`) starting at a token.
    pub(super) fn mention(&self, line: &Line, at: usize) -> Found {
        for (index, name) in self.names.iter().enumerate() {
            let fits = name.iter().enumerate().all(|(k, w)| line.text(at + k) == w);
            if fits && name.len() > 1 {
                return Some(('D', name.len(), Val::N(i128::try_from(index).ok()?)));
            }
        }
        // "both inlets", "all three pipes", "neither pipe", "the two pipes".
        let (mut next, mut size, mut denied, mut every) = (at, None, false, false);
        match line.text(at) {
            "both" | "either" => (next, size, every) = (at + 1, Some(2), true),
            "neither" => (next, size, denied, every) = (at + 1, Some(2), true, true),
            "all" | "each" | "every" => (next, every) = (at + 1, true),
            "no" => (next, denied, every) = (at + 1, true, true),
            "the" if matches!(line.toks.get(at + 1).map(|t| &t.kind), Some(Kind::Num(_))) => {
                (next, every) = (at + 1, true);
            }
            _ => {}
        }
        if every {
            if line.text(next) == "of" {
                next += 1;
            }
            if line.text(next) == "the" {
                next += 1;
            }
            if let Some(Kind::Num(n)) = line.toks.get(next).map(|t| &t.kind) {
                size = Some(n.whole()?);
                next += 1;
            }
        }
        let tok = line.toks.get(next).filter(|t| t.word())?;
        let members = self.members(&tok.text);
        if members.is_empty() {
            return None;
        }
        let len = next + 1 - at;
        let count = i128::try_from(members.len()).ok()?;
        let plural =
            tok.text.ends_with('s') && !self.names.iter().flatten().any(|w| *w == tok.text);
        let kind = match (every, plural) {
            (true, _) if size.is_some_and(|n| n != count) => '?',
            (true, _) if denied => 'Z',
            (true, _) | (false, true) => 'G',
            (false, false) if members.len() == 1 => 'D',
            _ => '?',
        };
        let all = members
            .iter()
            .filter_map(|i| i128::try_from(*i).ok())
            .collect();
        Some((kind, len, Val::List(all)))
    }
}

/// The noun that is said to be empty or full.
pub(super) fn vessel(lines: &[Line]) -> Option<String> {
    let mut found: Option<String> = None;
    // "The fish tank is full" shows which word of "the empty fish tank" counts.
    let stated = |word: &str| {
        lines.iter().any(|l| {
            (0..l.toks.len()).any(|i| {
                l.text(i) == word
                    && matches!(l.text(i + 1), "is" | "was")
                    && matches!(l.text(i + 2), "empty" | "full")
            })
        })
    };
    let mut note = |word: &str| {
        if EVERYDAY.contains(&word) || !word.bytes().all(|b| b.is_ascii_lowercase()) {
            return true;
        }
        if let Some(known) = &found {
            return known == word;
        }
        found = Some(word.to_string());
        true
    };
    for line in lines {
        for (i, tok) in line.toks.iter().enumerate() {
            if !matches!(tok.text.as_str(), "empty" | "full") {
                continue;
            }
            let article = matches!(line.before(i), "a" | "an" | "the");
            let noun = line.toks.get(i + 1).filter(|t| t.word() && article);
            let head = line
                .toks
                .get(i + 2)
                .filter(|t| t.word() && noun.is_some_and(|n| !n.stop) && stated(&t.text));
            if let Some(noun) = head.or(noun) {
                note(&noun.text).then_some(())?;
            }
            let mut back = i;
            while matches!(
                line.before(back),
                "completely" | "entirely" | "totally" | "first" | "again" | "still" | "quite"
            ) {
                back -= 1;
            }
            let linked = matches!(
                line.before(back),
                "is" | "was"
                    | "stands"
                    | "starts"
                    | "sits"
                    | "begins"
                    | "become"
                    | "becomes"
                    | "be"
            );
            if linked && back >= 2 {
                note(line.text(back - 2)).then_some(())?;
            }
        }
    }
    found
}

/// The devices named in the sentences that give filling and draining times.
pub(super) fn devices(lines: &[Line], vessel: String) -> Option<Devices> {
    let rated = |line: &Line| line.spans() > 0 && line.clocks() == 0;
    let recurs = |word: &str| {
        let twin = |t: &Tok| {
            t.word() && (t.text == word || single(&t.text) == word || t.text == single(word))
        };
        lines
            .iter()
            .filter(|l| !rated(l))
            .any(|l| l.toks.iter().any(twin))
    };
    let mut names: Vec<Vec<String>> = Vec::new();
    for line in lines.iter().filter(|l| rated(l)) {
        let mut run: Vec<String> = Vec::new();
        for (i, tok) in line.toks.iter().enumerate() {
            let text = tok.text.as_str();
            let naming = tok.word()
                && flow_verb(line, i).is_none()
                && !EVERYDAY.contains(&text)
                && !RATE_WORDS.contains(&text)
                && text != vessel
                && text.len() > 1
                && recurs(text);
            // A capital letter or a number right after the noun is its label.
            let label = !run.is_empty()
                && ((tok.word() && tok.proper() && !naming)
                    || matches!(&tok.kind, Kind::Num(n) if n.whole().is_some_and(|k| (1..=9).contains(&k))));
            if naming || label {
                run.push(text.to_string());
            }
            if (!naming || tok.stop || label) && !run.is_empty() {
                if !names.contains(&run) {
                    names.push(run.clone());
                }
                run.clear();
            }
        }
        if !run.is_empty() && !names.contains(&run) {
            names.push(run);
        }
    }
    // "both pipes" in a rate sentence speaks of the pipes already named.
    let all = names.clone();
    names.retain(|name| {
        let [word] = name.as_slice() else {
            return true;
        };
        let shared =
            |other: &&Vec<String>| *other != name && other.contains(&single(word).to_string());
        !all.iter().any(|o| shared(&o))
    });
    (1..=8)
        .contains(&names.len())
        .then_some(Devices { names, vessel })
}
