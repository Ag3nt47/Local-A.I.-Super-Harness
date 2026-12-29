//! Shared pieces: exact fractions, numbers, clock times, durations and
//! sentence splitting.

pub(super) use super::layout::Form;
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
