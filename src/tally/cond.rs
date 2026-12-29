//! Conditions on a whole number and its decimal digits, with three-valued
//! evaluation: a condition whose reading is unclear for one candidate says
//! so, and the caller defers unless another condition rules that candidate out.

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    pub(super) fn of<T: PartialOrd>(self, a: T, b: T) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Ne => a != b,
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
}

/// A digit position, counted from either end.
#[derive(Clone, Copy, Debug)]
pub(super) enum Pos {
    Left(usize),
    Right(usize),
    Middle,
}

impl Pos {
    fn of(self, digits: &[u8]) -> Option<u8> {
        let at = match self {
            Pos::Left(i) => i,
            Pos::Right(i) => digits.len().checked_sub(i + 1)?,
            Pos::Middle => (digits.len() % 2 == 1).then_some(digits.len() / 2)?,
        };
        digits.get(at).copied()
    }
}

/// A property of one number: a value, a digit, a digit sum, a dice total.
#[derive(Debug)]
pub(super) enum Test {
    Is(Cmp, u64),
    Even(bool),
    Multiple(u64),
    Prime,
    Square,
    Cube,
}

pub(super) fn prime(n: u64) -> Option<bool> {
    // Trial division stays cheap only for small values.
    if n > 100_000 {
        return None;
    }
    if n < 4 {
        return Some(n >= 2);
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return Some(false);
    }
    let mut k = 5;
    while k * k <= n {
        if n.is_multiple_of(k) || n.is_multiple_of(k + 2) {
            return Some(false);
        }
        k += 6;
    }
    Some(true)
}

fn power(n: u64, exponent: u32) -> bool {
    let (mut low, mut high) = (0u64, 1_000_001u64);
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        match mid.checked_pow(exponent) {
            Some(p) if p <= n => low = mid,
            _ => high = mid,
        }
    }
    low.checked_pow(exponent) == Some(n)
}

impl Test {
    pub(super) fn of(&self, n: u64) -> Option<bool> {
        Some(match self {
            Test::Is(cmp, k) => cmp.of(n, *k),
            Test::Even(even) => n.is_multiple_of(2) == *even,
            Test::Multiple(k) => n.checked_rem(*k)? == 0,
            Test::Prime => prime(n)?,
            Test::Square => power(n, 2),
            Test::Cube => power(n, 3),
        })
    }
}

#[derive(Debug)]
pub(super) enum Cond {
    /// How many of the listed divisors divide the value.
    Divides(Vec<u64>, Cmp, usize),
    Remainder(u64, u64),
    Value(Test),
    /// The number of digits, as a condition in its own right.
    Long(usize),
    /// A number of digits mentioned in passing ("its four digits add up to
    /// 9"); a mismatch is unclear, not false.
    Length(usize),
    /// All digits differ. A stated count must also be the length.
    Different(Option<usize>),
    /// How often one digit occurs.
    Holds(u8, Cmp, usize),
    /// The sum of some digits, or of all when no position is listed.
    Sum(Vec<Pos>, Test),
    Product(Test),
    Digit(Pos, Test),
    DigitIn(Pos, Vec<u8>),
    /// Weighted digits plus a constant, compared with zero.
    Linear(Vec<(Pos, i64)>, i64, Cmp),
    Gap(Pos, Pos, u64),
    Palindrome,
    /// Digits rise or fall left to right; `strict` says repeats were ruled out
    /// in words, otherwise a repeat makes the reading unclear.
    Ordered {
        rising: bool,
        strict: bool,
    },
    /// One digit before another, optionally right next to it.
    Before(u8, u8, bool),
    /// Exactly these digits, each as often as listed.
    Uses(Vec<u8>),
}

impl Cond {
    /// `None` means the condition has no clear reading for this candidate.
    pub(super) fn holds(&self, value: u64, digits: &[u8]) -> Option<bool> {
        Some(match self {
            Cond::Divides(divisors, cmp, wanted) => {
                let mut hits = 0;
                for k in divisors {
                    hits += usize::from(value.checked_rem(*k)? == 0);
                }
                cmp.of(hits, *wanted)
            }
            Cond::Remainder(k, r) => value.checked_rem(*k)? == *r,
            Cond::Value(test) => test.of(value)?,
            Cond::Long(n) => digits.len() == *n,
            Cond::Length(n) => (digits.len() == *n).then_some(true)?,
            Cond::Different(count) => {
                if count.is_some_and(|n| n != digits.len()) {
                    return None;
                }
                let mut seen = [false; 10];
                digits.iter().all(|d| {
                    let slot = seen.get_mut(usize::from(*d));
                    slot.is_some_and(|s| !std::mem::replace(s, true))
                })
            }
            Cond::Holds(d, cmp, n) => cmp.of(digits.iter().filter(|x| *x == d).count(), *n),
            Cond::Sum(places, test) => {
                let mut sum = 0u64;
                if places.is_empty() {
                    sum = digits.iter().map(|d| u64::from(*d)).sum();
                }
                for place in places {
                    sum += u64::from(place.of(digits)?);
                }
                test.of(sum)?
            }
            Cond::Product(test) => test.of(digits.iter().map(|d| u64::from(*d)).product())?,
            Cond::Digit(place, test) => test.of(u64::from(place.of(digits)?))?,
            Cond::DigitIn(place, allowed) => allowed.contains(&place.of(digits)?),
            Cond::Linear(terms, constant, cmp) => {
                let mut total = *constant;
                for (place, weight) in terms {
                    total = total.checked_add(weight.checked_mul(i64::from(place.of(digits)?))?)?;
                }
                cmp.of(total, 0)
            }
            Cond::Gap(a, b, gap) => u64::from(a.of(digits)?.abs_diff(b.of(digits)?)) == *gap,
            Cond::Palindrome => digits.iter().eq(digits.iter().rev()),
            Cond::Ordered { rising, strict } => {
                let pairs = || digits.iter().zip(digits.iter().skip(1));
                let weak = pairs().all(|(a, b)| if *rising { a <= b } else { a >= b });
                let repeat = pairs().any(|(a, b)| a == b);
                if weak && repeat && !strict {
                    return None;
                }
                weak && !repeat
            }
            Cond::Before(a, b, adjacent) => {
                let find = |d: &u8| {
                    let mut at = digits.iter().enumerate().filter(|(_, x)| *x == d);
                    let first = at.next()?.0;
                    at.next().is_none().then_some(first)
                };
                // "The 9" only names one place when that digit occurs once.
                let (a, b) = (find(a)?, find(b)?);
                if *adjacent {
                    a + 1 == b
                } else {
                    a < b
                }
            }
            Cond::Uses(wanted) => {
                let mut left = [0i32; 10];
                for d in wanted {
                    *left.get_mut(usize::from(*d))? += 1;
                }
                for d in digits {
                    *left.get_mut(usize::from(*d))? -= 1;
                }
                left.iter().all(|n| *n == 0)
            }
        })
    }
}

/// Whether a candidate meets every condition. A failed condition settles it;
/// otherwise one unclear condition makes the whole answer unclear.
pub(super) fn all(conds: &[Cond], value: u64, digits: &[u8]) -> Option<bool> {
    let mut clear = true;
    for cond in conds {
        match cond.holds(value, digits) {
            Some(false) => return Some(false),
            Some(true) => {}
            None => clear = false,
        }
    }
    clear.then_some(true)
}

/// The decimal digits of a value, most significant first.
pub(super) fn digits(value: u64, buffer: &mut [u8; 20]) -> &[u8] {
    let mut rest = value;
    let mut start = buffer.len();
    for slot in buffer.iter_mut().rev() {
        *slot = (rest % 10) as u8;
        rest /= 10;
        start -= 1;
        if rest == 0 {
            break;
        }
    }
    buffer.get(start..).unwrap_or(&[])
}
