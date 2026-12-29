//! One sentence: its words, its figures with their units, and which parts of
//! it a reader has taken as read.

use super::exact::{day_number, dec, whole};
use crate::harness::pattern::Regex;
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Money,
    Percent,
    Clock,
    Date,
    Ordinal,
    Plain,
    /// A count in words, from three up.
    Word,
}

/// A figure in a sentence. Money, percentages and plain figures are held in
/// ten-thousandths; clocks in minutes; dates in days; the rest as they are.
#[derive(Clone, Copy)]
pub(super) struct Num {
    pub kind: Kind,
    pub value: i128,
    pub from: usize,
    pub to: usize,
}

pub(super) struct Sent {
    pub raw: String,
    pub low: String,
    pub nums: Vec<Num>,
    /// Spans of the words: runs of letters, digits and apostrophes.
    pub words: Vec<(usize, usize)>,
    pub ask: bool,
    /// A line of its own with no stop at its end.
    pub heading: bool,
    /// The list marker the line began with, in lower case; empty when none.
    pub label: String,
    /// What stands before the colon that this part of a line hangs on:
    /// "Out: no badge; score below 5".
    pub lead: String,
    pub used: RefCell<Vec<bool>>,
    pub touched: Cell<bool>,
    /// The rule read here is beyond doubt, however strange its other words.
    pub vouched: Cell<bool>,
    /// Denials a reader took with the name they turn.
    pub turned: RefCell<Vec<(usize, usize)>>,
    pub allow: RefCell<Vec<&'static str>>,
}

const COUNTS: [&str; 18] = [
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];
const ORDINALS: [&str; 10] = [
    "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh",
    "twelfth",
];

fn figures(low: &str) -> Vec<Num> {
    let pattern = re!(
        r"(?-u)\b(\d{4})-(\d{2})-(\d{2})\b|\b(\d{1,2}):(\d{2})\b|\$ ?(\d+(?:,\d{3})+|\d+(?:\.\d+)?)|\b(\d+(?:\.\d+)?) ?(?:%|percent\b|per cent\b)|\b(\d+)(?:st|nd|rd|th)\b|\bx ?(\d+(?:\.\d+)?)\b|\b(\d+(?:\.\d+)?)(?:kg|kwh|km|lbs?|dp|x)?\b|\b(third|fourth|fifth|sixth|seventh|eighth|ninth|tenth|eleventh|twelfth)\b|\b(three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty)\b"
    );
    let mut out = Vec::new();
    for c in pattern.captures_iter(low) {
        let Some(all) = c.get(0) else { continue };
        let text = |i: usize| c.get(i).map_or("", |m| m.as_str());
        let found = if c.get(1).is_some() {
            day_number(
                whole(text(1)).unwrap_or(0),
                whole(text(2)).unwrap_or(0),
                whole(text(3)).unwrap_or(0),
            )
            .map(|d| (Kind::Date, d))
        } else if c.get(4).is_some() {
            match (whole(text(4)), whole(text(5))) {
                (Some(h), Some(m)) if h < 24 && m < 60 || h == 24 && m == 0 => {
                    Some((Kind::Clock, h * 60 + m))
                }
                _ => None,
            }
        } else if c.get(6).is_some() {
            dec(&text(6).replace(',', "")).map(|v| (Kind::Money, v))
        } else if c.get(7).is_some() {
            dec(text(7)).map(|v| (Kind::Percent, v))
        } else if c.get(8).is_some() {
            whole(text(8)).map(|v| (Kind::Ordinal, v))
        } else if c.get(9).is_some() {
            dec(text(9)).map(|v| (Kind::Plain, v))
        } else if c.get(10).is_some() {
            dec(text(10)).map(|v| (Kind::Plain, v))
        } else if c.get(11).is_some() {
            ORDINALS
                .iter()
                .position(|w| *w == text(11))
                .map(|i| (Kind::Ordinal, i as i128 + 3))
        } else {
            COUNTS
                .iter()
                .position(|w| *w == text(12))
                .map(|i| (Kind::Word, i as i128 + 3))
        };
        // A figure that cannot be read still has to be accounted for.
        let (kind, value) = found.unwrap_or((Kind::Plain, -1));
        out.push(Num {
            kind,
            value,
            from: all.start(),
            to: all.end(),
        });
    }
    out
}

impl Sent {
    pub(super) fn new(raw: &str, ask: bool, heading: bool, label: &str) -> Sent {
        // Headers read underscores as spaces, so the wording does too.
        let low = raw.to_ascii_lowercase().replace('_', " ");
        let mut words = Vec::new();
        let mut start = None;
        for (i, b) in low.bytes().chain(std::iter::once(b' ')).enumerate() {
            let inside = b.is_ascii_alphanumeric() || b == b'\'';
            match (inside, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    words.push((s, i));
                    start = None;
                }
                _ => {}
            }
        }
        Sent {
            raw: raw.to_string(),
            nums: figures(&low),
            used: RefCell::new(vec![false; low.len()]),
            low,
            words,
            ask,
            heading,
            label: label.to_ascii_lowercase(),
            lead: String::new(),
            touched: Cell::new(false),
            vouched: Cell::new(false),
            turned: RefCell::new(Vec::new()),
            allow: RefCell::new(Vec::new()),
        }
    }

    pub(super) fn mark(&self, from: usize, to: usize) {
        if let Some(span) = self.used.borrow_mut().get_mut(from..to) {
            span.fill(true);
        }
    }

    pub(super) fn free(&self, from: usize, to: usize) -> bool {
        self.used
            .borrow()
            .get(from..to)
            .is_some_and(|u| !u.contains(&true))
    }

    /// True when every byte of a stretch has been read: a figure of which
    /// only a part was taken for something else has not been.
    pub(super) fn covered(&self, from: usize, to: usize) -> bool {
        self.used
            .borrow()
            .get(from..to)
            .is_some_and(|u| !u.contains(&false))
    }

    /// True when every word of a stretch has been read.
    pub(super) fn taken(&self, from: usize, to: usize) -> bool {
        let used = self.used.borrow();
        self.words
            .iter()
            .filter(|w| w.0 >= from && w.1 <= to)
            .all(|w| used.get(w.0) == Some(&true))
    }

    pub(super) fn use_num(&self, num: &Num) {
        self.mark(num.from, num.to);
    }

    /// Figures of one kind that nothing has used yet.
    pub(super) fn open(&self, kind: Kind) -> Vec<Num> {
        self.nums
            .iter()
            .filter(|n| n.kind == kind && self.free(n.from, n.to))
            .copied()
            .collect()
    }

    pub(super) fn has(&self, pattern: &Regex) -> bool {
        pattern.is_match(&self.low)
    }

    /// Marks every match that touches nothing already used; says how many.
    pub(super) fn takes(&self, pattern: &Regex) -> usize {
        let spans: Vec<(usize, usize)> = pattern
            .find_iter(&self.low)
            .map(|m| (m.start(), m.end()))
            .filter(|(from, to)| self.free(*from, *to))
            .collect();
        for (from, to) in &spans {
            self.mark(*from, *to);
        }
        spans.len()
    }

    pub(super) fn word(&self, i: usize) -> &str {
        let word = self
            .words
            .get(i)
            .and_then(|(from, to)| self.low.get(*from..*to))
            .unwrap_or("");
        let word = word.strip_suffix("'s").unwrap_or(word);
        word.trim_matches('\'')
    }

    /// Up to so many bytes of text before a place.
    pub(super) fn before(&self, place: usize, reach: usize) -> &str {
        let mut from = place.saturating_sub(reach);
        while !self.low.is_char_boundary(from) {
            from += 1;
        }
        self.low.get(from..place).unwrap_or("")
    }

    pub(super) fn after(&self, place: usize, reach: usize) -> &str {
        let to = (place + reach).min(self.low.len());
        self.low.get(place..to).unwrap_or("")
    }

    /// The part of the sentence around a place, between commas, colons,
    /// brackets and dashes.
    pub(super) fn clause(&self, place: usize) -> (usize, usize) {
        let bytes = self.low.as_bytes();
        let edge = |i: usize| {
            bytes.get(i).is_some_and(|b| {
                matches!(b, b',' | b':' | b'(' | b')' | b';')
                    || *b == b'-'
                        && bytes.get(i + 1) == Some(&b' ')
                        && i.checked_sub(1).and_then(|p| bytes.get(p)) == Some(&b' ')
            })
        };
        let from = (0..place.min(bytes.len()))
            .rev()
            .find(|&i| edge(i))
            .map_or(0, |i| i + 1);
        let to = (place..bytes.len())
            .find(|&i| edge(i))
            .unwrap_or(bytes.len());
        (from, to)
    }

    pub(super) fn text(&self, from: usize, to: usize) -> &str {
        self.low.get(from..to).unwrap_or("")
    }

    /// Places where a header is named, as spans of text: all its words in
    /// order, the last one in either number.
    pub(super) fn phrase(&self, phrase: &str) -> Vec<(usize, usize)> {
        let parts: Vec<&str> = phrase.split(' ').filter(|p| !p.is_empty()).collect();
        let mut out = Vec::new();
        for i in 0..self.words.len() {
            let fits = !parts.is_empty()
                && parts.iter().enumerate().all(|(k, part)| {
                    if k + 1 == parts.len() {
                        same(part, self.word(i + k))
                    } else {
                        *part == self.word(i + k)
                    }
                });
            if let (true, Some(first), Some(last)) = (
                fits,
                self.words.get(i),
                self.words.get(i + parts.len().saturating_sub(1)),
            ) {
                out.push((first.0, last.1));
            }
        }
        out
    }

    /// Says a rule was read here, and which rule words belong to it.
    pub(super) fn touch(&self, allow: &[&'static str]) {
        self.touched.set(true);
        self.allow.borrow_mut().extend_from_slice(allow);
    }

    pub(super) fn vouch(&self) {
        self.vouched.set(true);
    }

    /// True when a word of the list stands in the sentence.
    pub(super) fn any(&self, list: &[&str]) -> bool {
        (0..self.words.len()).any(|i| list.contains(&self.word(i)))
    }
}

/// True when the sentence writes a value from the data as a word of its own.
/// A value with a capital must match as written: zone "A" is not the
/// article, plan "Day" is not a day.
pub(super) fn names(s: &Sent, value: &str) -> bool {
    !spots(s, value).is_empty()
}

/// Where a sentence writes a value from the data.
pub(super) fn spots(s: &Sent, value: &str) -> Vec<(usize, usize)> {
    if value.is_empty() {
        return Vec::new();
    }
    let exact = value.len() <= 2 || value.bytes().any(|b| b.is_ascii_uppercase());
    let hay = if exact { &s.raw } else { &s.low };
    let needle = if exact {
        value.to_string()
    } else {
        value.to_ascii_lowercase()
    };
    let bytes = hay.as_bytes();
    let edge = |i: Option<usize>| {
        i.and_then(|i| bytes.get(i))
            .is_none_or(|b| !b.is_ascii_alphanumeric())
    };
    hay.match_indices(&needle)
        .map(|(at, _)| (at, at + needle.len()))
        .filter(|(from, to)| edge(from.checked_sub(1)) && edge(Some(*to)))
        .collect()
}

/// Singular and plural of one word compare equal.
pub(super) fn same(a: &str, b: &str) -> bool {
    let plural = |one: &str, many: &str| {
        many.strip_suffix('s') == Some(one)
            || many.strip_suffix("es") == Some(one)
            || one
                .strip_suffix('y')
                .is_some_and(|stem| many.strip_suffix("ies") == Some(stem))
    };
    !a.is_empty()
        && crate::harness::wordlist::may_match(a, b)
        && (a == b || plural(a, b) || plural(b, a))
}
