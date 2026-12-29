//! Shared pieces: exact fractions, numbers, clock times, durations and
//! sentence splitting.

use super::calendar::weekday;
pub(super) use super::layout::{form, Form};
use std::cmp::Ordering;

/// Fractions stay below this size so that comparing two never overflows.
const LIMIT: i128 = 1_000_000_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Q {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Q {
    pub(super) const ZERO: Q = Q { n: 0, d: 1 };
    pub(super) const ONE: Q = Q { n: 1, d: 1 };

    pub(super) fn new(n: i128, d: i128) -> Option<Q> {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            return None;
        }
        let g = gcd(n, d).max(1);
        let (mut n, mut d) = (n / g, d / g);
        if d < 0 {
            (n, d) = (-n, -d);
        }
        (n.abs() <= LIMIT && d <= LIMIT).then_some(Q { n, d })
    }

    pub(super) fn int(n: i128) -> Option<Q> {
        Q::new(n, 1)
    }

    pub(super) fn plus(self, o: Q) -> Option<Q> {
        let n = self
            .n
            .checked_mul(o.d)?
            .checked_add(o.n.checked_mul(self.d)?)?;
        Q::new(n, self.d.checked_mul(o.d)?)
    }

    pub(super) fn minus(self, o: Q) -> Option<Q> {
        self.plus(Q { n: -o.n, d: o.d })
    }

    pub(super) fn times(self, o: Q) -> Option<Q> {
        Q::new(self.n.checked_mul(o.n)?, self.d.checked_mul(o.d)?)
    }

    pub(super) fn over(self, o: Q) -> Option<Q> {
        Q::new(self.n.checked_mul(o.d)?, self.d.checked_mul(o.n)?)
    }

    /// The value when it is a whole number.
    pub(super) fn whole(self) -> Option<i128> {
        (self.d == 1).then_some(self.n)
    }

    pub(super) fn positive(self) -> bool {
        self.n > 0
    }

    pub(super) fn negative(self) -> bool {
        self.n < 0
    }
}

impl Ord for Q {
    fn cmp(&self, o: &Q) -> Ordering {
        // Both products are below LIMIT squared, well inside i128.
        (self.n * o.d).cmp(&(o.n * self.d))
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Q) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

const UNITS: [&str; 20] = [
    "zero",
    "one",
    "two",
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
];
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const ORDINALS: [&str; 20] = [
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
    "seventeenth",
    "eighteenth",
    "nineteenth",
    "twentieth",
];
pub(super) fn digits(s: &str, most: usize) -> Option<i128> {
    if s.is_empty() || s.len() > most || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// A whole number written in digits or in words up to ninety-nine.
pub(super) fn count(s: &str) -> Option<i128> {
    if let Some(n) = digits(s, 7) {
        return Some(n);
    }
    if let Some(i) = UNITS.iter().position(|u| *u == s) {
        return i128::try_from(i).ok();
    }
    let (tens, unit) = match s.split_once('-') {
        Some((t, u)) => (t, Some(u)),
        None => (s, None),
    };
    let t = i128::try_from(TENS.iter().position(|w| *w == tens)?).ok()? * 10 + 20;
    match unit {
        None => Some(t),
        Some(u) => {
            let i = i128::try_from(UNITS.iter().position(|x| *x == u)?).ok()?;
            (1..=9).contains(&i).then_some(t + i)
        }
    }
}

/// A whole number or a short decimal.
pub(super) fn quantity(s: &str) -> Option<Q> {
    if let Some((whole, part)) = s.split_once('.') {
        let scale = [10, 100, 1000].get(part.len().checked_sub(1)?).copied()?;
        return Q::new(digits(whole, 7)? * scale + digits(part, 3)?, scale);
    }
    Q::int(count(s)?)
}

/// A position such as "third" or "12th", counted from one.
pub(super) fn ordinal(s: &str) -> Option<i128> {
    if let Some(i) = ORDINALS.iter().position(|o| *o == s) {
        return i128::try_from(i + 1).ok();
    }
    let cut = s.len().checked_sub(2)?;
    let (number, suffix) = (s.get(..cut)?, s.get(cut..)?);
    let n = digits(number, 4)?;
    let right = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    (suffix == right && n > 0).then_some(n)
}

/// A length of time in minutes.
pub(super) fn span(s: &str) -> Option<Q> {
    let fixed = match s {
        "half an hour" => 30,
        "an hour" => 60,
        "an hour and a half" => 90,
        "a quarter of an hour" => 15,
        _ => 0,
    };
    if fixed > 0 {
        return Q::int(fixed);
    }
    let hour = |u: &str| matches!(u, "hours" | "hour" | "hrs" | "hr");
    let minute = |u: &str| matches!(u, "minutes" | "minute" | "mins" | "min");
    let words: Vec<&str> = s.split(' ').collect();
    let mixed = |h: &str, m: &str| {
        let (h, m) = (count(h)?, count(m)?);
        (m < 60).then_some(())?;
        Q::int(h.checked_mul(60)?.checked_add(m)?)
    };
    match words.as_slice() {
        [n, u] if hour(u) => quantity(n)?.times(Q::int(60)?),
        [n, u] if minute(u) => quantity(n),
        [n, "and", "a", "half", u] if hour(u) => {
            Q::int(count(n)?.checked_mul(60)?.checked_add(30)?)
        }
        [h, u, m, v] if hour(u) && minute(v) => mixed(h, m),
        [h, u, "and", m, v] if hour(u) && minute(v) => mixed(h, m),
        _ => None,
    }
}

/// A 24-hour clock time as minutes after midnight.
pub(super) fn clock(s: &str) -> Option<i128> {
    let (h, m) = s.split_once(':')?;
    if m.len() != 2 {
        return None;
    }
    let (h, m) = (digits(h, 2)?, digits(m, 2)?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A whole minute of the day written as HH:MM.
pub(super) fn hhmm(minutes: i128) -> Option<String> {
    (0..1440)
        .contains(&minutes)
        .then(|| format!("{:02}:{:02}", minutes / 60, minutes % 60))
}

/// Words that change what a phrase means, so a free name may not contain them.
const LOADED: &[&str] = &[
    "a",
    "an",
    "the",
    "that",
    "which",
    "who",
    "whose",
    "not",
    "never",
    "no",
    "except",
    "unless",
    "if",
    "when",
    "while",
    "only",
    "half",
    "twice",
    "double",
    "triple",
    "every",
    "each",
    "both",
    "all",
    "and",
    "or",
    "but",
    "then",
    "also",
    "instead",
    "suppose",
    "is",
    "are",
    "was",
    "were",
    "be",
    "it",
    "its",
    "they",
    "them",
    "their",
    "he",
    "she",
    "his",
    "her",
    "you",
    "your",
    "we",
    "together",
    "alone",
    "other",
    "another",
    "same",
    "at",
    "in",
    "on",
    "from",
    "to",
    "almost",
    "nearly",
    "about",
    "roughly",
    "approximately",
    "around",
    "over",
    "under",
    "within",
    "less",
    "more",
    "than",
    "least",
    "most",
    "some",
    "any",
    "many",
    "few",
    "several",
    "part",
    "partly",
    "quarter",
    "next",
    "last",
    "different",
    "extra",
    "again",
    "still",
    "just",
    "even",
    "per",
    "by",
    "for",
    "with",
    "without",
    "before",
    "after",
    "until",
    "since",
    "during",
    "once",
];

/// A free name of at most `most` ordinary words.
pub(super) fn plain(s: &str, most: usize) -> bool {
    let mut words = 0;
    for word in s.split(' ') {
        words += 1;
        let letters = word
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'\'');
        let starts = word
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric);
        let counts = count(word).is_some() || ordinal(word).is_some();
        if !letters || !starts || LOADED.contains(&word) || counts || weekday(word).is_some() {
            return false;
        }
    }
    words <= most
}

/// A one-word label such as "p", "a" or "2" for a clock or a device.
pub(super) fn label(s: &str) -> bool {
    let short = s.len() == 1 || s.bytes().all(|b| b.is_ascii_digit());
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()) && (short || plain(s, 1))
}

/// Lower-cased sentences and semicolon clauses without their closing marks.
pub(super) fn sentences(task: &str) -> Option<Vec<String>> {
    if task.len() > 4096 || !task.is_ascii() {
        return None;
    }
    let lower = task.to_ascii_lowercase().replace("e.g.", "for example");
    let flat = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    // "2 hours and 30 minutes" must survive later splitting on "and".
    let flat = re!(r"\b(hours?) and (\d+ min)").replace_all(&flat, "$1 $2");
    let bytes = flat.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let closes = match b {
            b';' => true,
            b'.' | b'?' | b'!' => bytes.get(i + 1).is_none_or(|n| *n == b' '),
            _ => false,
        };
        if closes {
            out.push(flat.get(start..i)?.trim().trim_end_matches(',').to_string());
            start = i + 1;
        }
    }
    out.push(flat.get(start..)?.trim().to_string());
    out.retain(|s| !s.is_empty());
    // A layout tacked onto a question, "..., as HH:MM", becomes its own sentence.
    let mut split = Vec::new();
    for s in out {
        let tail = re!(
            r"^(?:(.+?),? )?\(?(?:(?:in|as|using) )?(?:24-hour )?(hh:mm|yyyy-mm-dd)(?: format| form| notation)?\)?$"
        )
        .captures(&s)
        .filter(|_| form(&s).is_none());
        match tail {
            Some(c) => {
                split.extend(c.get(1).map(|m| m.as_str().to_string()));
                split.push(format!("use {}", c.get(2)?.as_str()));
            }
            None => split.push(s),
        }
    }
    (split.len() <= 24).then_some(split)
}

/// Splits a sentence into the clauses a list joins with commas and "and".
pub(super) fn clauses(s: &str) -> Vec<&str> {
    re!(r", and |, | and ").split(s).collect()
}
