//! A price that changes with the amount used, read step by step.

use super::{Kind, Num, Prose, Sent, UNIT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Role {
    /// "the first 10"
    Start,
    /// "the next 15"
    Width,
    /// "beyond 25"
    Above,
    /// "up to 80"
    UpTo,
    /// "from the 26th", "26 and above"
    From,
    /// "11 to 25"
    Range(i128),
    Bare,
}

/// A whole number of units, or the place of one ("the 25th").
pub(super) fn units(n: &Num) -> Option<i128> {
    match n.kind {
        Kind::Plain if n.value >= 0 && n.value % UNIT == 0 => Some(n.value / UNIT),
        Kind::Ordinal | Kind::Word => Some(n.value),
        _ => None,
    }
}

/// True for a count in words that sets a step: "the first ten days".
pub(super) fn placed(s: &Sent, n: &Num) -> bool {
    re!(r"(?-u)\b(?:first|next|after|beyond|over|above|past|following|further|up to)(?: the| those| these)? $")
        .is_match(s.before(n.from, 20))
        || s.after(n.to, 5) == " days" && (n.from == 0 || s.before(n.from, 5).ends_with("for "))
}

/// How a figure in a sentence about steps is meant, from the words around
/// it. Marks those words.
pub(super) fn role(s: &Sent, n: &Num, next: Option<&Num>) -> Role {
    if let Some(hi) = next.and_then(|m| {
        let joined = re!(r"(?-u)^ ?(?:to|-|through|thru|until|up to)(?: the)? ?$")
            .is_match(s.text(n.to, m.from));
        joined.then(|| units(m)).flatten()
    }) {
        return Role::Range(hi);
    }
    let before = s.before(n.from, 22);
    let base = n.from - before.len();
    let lead = |pattern: &crate::harness::pattern::Regex| {
        pattern
            .find(before)
            .map(|m| s.mark(base + m.start(), base + m.end()))
    };
    if lead(re!(r"(?-u)\b(?:beyond|after|over|above|past) the first ?$")).is_some() {
        return Role::Above;
    }
    if lead(re!(r"(?-u)\b(?:first|initial|opening)(?: the)? ?$")).is_some() {
        return Role::Start;
    }
    if lead(re!(
        r"(?-u)\b(?:next|following|further|another|subsequent|additional)(?: the)? ?$"
    ))
    .is_some()
    {
        return Role::Width;
    }
    if lead(re!(
        r"(?-u)(?:\b(?:beyond|above|over|past|exceeding|exceeds?|more than|greater than|after|on top of|in excess of|excess of)|>)(?: the| those| these| that| day| unit)? ?$"
    ))
    .is_some()
    {
        return Role::Above;
    }
    let days = s.after(n.to, 5) == " days";
    if days && (n.from == 0 || lead(re!(r"(?-u)\bfor ?$")).is_some()) {
        return Role::Start;
    }
    if lead(re!(r"(?-u)\b(?:up to|until|to)(?: the| day)? ?$")).is_some() {
        return Role::UpTo;
    }
    if lead(re!(
        r"(?-u)\b(?:from|starting (?:with|at|from|on)|as of)(?: the| day| unit)? ?$"
    ))
    .is_some()
    {
        return Role::From;
    }
    let after = s.after(n.to, 22);
    if let Some(m) =
        re!(r"(?-u)^ (?:\w+ )?(?:after (?:that|those|them)|more\b|further\b)").find(after)
    {
        s.mark(n.to + m.start(), n.to + m.end());
        return Role::Width;
    }
    if let Some(m) =
        re!(r"(?-u)^\+|^ (?:\w+ )?(?:or more|and (?:above|over|up)|onwards?|upwards?|on\b)")
            .find(after)
    {
        s.mark(n.to + m.start(), n.to + m.end());
        return Role::From;
    }
    Role::Bare
}

/// The steps of a price list: where each step ends, and its price per unit;
/// the last step has no end.
pub(super) struct Steps {
    pub ends: Vec<i128>,
    pub rates: Vec<i128>,
}

impl Steps {
    /// The price of so many units, in ten-thousandths.
    pub(super) fn cost(&self, used: i128) -> Option<i128> {
        let (mut cost, mut floor) = (0i128, 0i128);
        for (i, rate) in self.rates.iter().enumerate() {
            let top = self.ends.get(i).map_or(used, |end| used.min(*end));
            if top > floor {
                cost = cost.checked_add((top - floor).checked_mul(*rate)?)?;
                floor = top;
            }
        }
        Some(cost)
    }
}

/// Reads the steps from the sentences that hold both prices and counts,
/// taken in the order they are told.
/// Each price has its own figures: all of them when it is alone in its
/// sentence, else the ones before it or after it, as the sentence begins.
pub(super) fn steps(prose: &Prose, unit: Option<&crate::harness::pattern::Regex>) -> Option<Steps> {
    // (price, the figures told with it)
    let mut tiers: Vec<(i128, Vec<(Role, i128)>)> = Vec::new();
    for s in &prose.sents {
        s.takes(re!(
            r"(?-u)\b(?:band|tier|step|level|block|bracket|stage) \d\b"
        ));
        let prices = s.open(Kind::Money);
        let counts: Vec<Num> = s
            .nums
            .iter()
            .filter(|n| {
                matches!(n.kind, Kind::Plain | Kind::Ordinal)
                    || n.kind == Kind::Word && placed(s, n)
            })
            .filter(|n| s.free(n.from, n.to))
            .copied()
            .collect();
        // A price with no figure is a step only where it is plainly per unit.
        let rest = re!(
            r"(?-u)\b(?:after|beyond|over|above|past) (?:that|those|this)\b[ -~]*\$[0-9.]+ (?:each|apiece|per|a|an|for each|for every)\b"
        );
        let lone = counts.is_empty()
            && (unit.is_some_and(|u| s.has(u)) || !tiers.is_empty() && s.has(rest));
        if prices.is_empty() || counts.is_empty() && !lone {
            continue;
        }
        let price_first = prices.first().map(|p| p.from) < counts.first().map(|c| c.from);
        let mut told: Vec<Vec<(Role, i128)>> = vec![Vec::new(); prices.len()];
        let mut skip = false;
        for (i, n) in counts.iter().enumerate() {
            if skip {
                skip = false;
                continue;
            }
            let value = units(n)?;
            let found = role(s, n, counts.get(i + 1));
            // Which price the figure belongs to.
            let at = if prices.len() == 1 {
                0
            } else if price_first {
                prices.iter().rposition(|p| p.from < n.from)?
            } else {
                prices.iter().position(|p| p.from > n.from)?
            };
            if let Role::Range(_) = found {
                skip = true;
                if let Some(hi) = counts.get(i + 1) {
                    s.mark(n.to, hi.from);
                    s.use_num(hi);
                }
            }
            told.get_mut(at)?.push((found, value));
            s.use_num(n);
        }
        // "Each later day": a first step went before it and is not told.
        let follows = re!(
            r"(?-u)\b(?:later|further|extra|additional|next|rest|remaining|other|(?:after|beyond|over|above|past) (?:that|this|those|these))\b"
        );
        if tiers.is_empty() && counts.is_empty() && s.has(follows) {
            return None;
        }
        for (p, figures) in prices.iter().zip(told) {
            s.use_num(p);
            tiers.push((p.value, figures));
        }
        // "Anything more than that" is the open step.
        s.takes(re!(r"(?-u)\b(?:more than|over|above|beyond|after|past|on top of) (?:that|those|this|these)\b"));
        s.touch(&["anything", "everything", "rest", "than", "times"]);
    }
    let last = tiers.len().checked_sub(1)?;
    if tiers.len() > 6 {
        return None;
    }
    let mut ends: Vec<i128> = Vec::new();
    for (i, (_, figures)) in tiers.iter().enumerate() {
        let floor = ends.last().copied().unwrap_or(0);
        if i == last {
            // The open step may only repeat where the one before it ended.
            let fits = figures.iter().all(|(role, n)| match role {
                Role::Above => *n == floor,
                Role::From => *n == floor + 1,
                _ => false,
            });
            if !fits || floor == 0 && !figures.is_empty() {
                return None;
            }
            continue;
        }
        let mut end: Option<i128> = None;
        let mut set = |value: i128| -> Option<()> {
            if end.is_some_and(|e| e != value) {
                return None;
            }
            end = Some(value);
            Some(())
        };
        for (role, n) in figures {
            match role {
                Role::Start if i == 0 => set(*n)?,
                Role::Width => set(floor + n)?,
                Role::UpTo => set(*n)?,
                Role::Range(hi) if *n == floor + 1 || *n == floor && i == 0 => set(*hi)?,
                _ => return None,
            }
        }
        let end = end?;
        if end <= floor {
            return None;
        }
        ends.push(end);
    }
    if last > 0 && ends.len() != last {
        return None;
    }
    Some(Steps {
        ends,
        rates: tiers.iter().map(|(rate, _)| *rate).collect(),
    })
}
