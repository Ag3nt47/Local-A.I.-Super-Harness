//! Exhaustive search for the whole-number counts that satisfy a small set of
//! linear rules. Totals bound the search; the last counts are solved for
//! rather than tried, so the work stays small.

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Op {
    Eq,
    Ge,
}

/// `sum(coef[i] * x[i]) op rhs`.
pub(super) struct Rule {
    pub(super) coef: Vec<i128>,
    pub(super) op: Op,
    pub(super) rhs: i128,
}

/// Tries every assignment within the totals and keeps count of the fits.
struct Search<'a> {
    rules: &'a [Rule],
    /// Totals with no negative weights: a partial sum above one is a dead end.
    caps: Vec<&'a Rule>,
    /// Two totals that together fix the last two counts, if there are such.
    pair: Option<(&'a Rule, &'a Rule)>,
    limit: Vec<i128>,
    steps: u32,
    found: Vec<Vec<i128>>,
}

fn dot(rule: &Rule, x: &[i128]) -> i128 {
    rule.coef.iter().zip(x).map(|(c, v)| c * v).sum()
}

impl Search<'_> {
    fn record(&mut self, x: &[i128]) {
        let fits = self.rules.iter().all(|r| match r.op {
            Op::Eq => dot(r, x) == r.rhs,
            Op::Ge => dot(r, x) >= r.rhs,
        });
        if fits && self.found.len() < 2 {
            self.found.push(x.to_vec());
        }
    }

    /// `None` when the search is too large to finish.
    fn walk(&mut self, x: &mut Vec<i128>, depth: usize) -> Option<()> {
        self.steps += 1;
        if self.steps > 30_000 {
            return None;
        }
        let last = x.len().checked_sub(1)?;
        // The final counts follow from the totals instead of being tried.
        if let (true, Some((p, q))) = (depth + 1 == last, self.pair) {
            let (a1, b1, c1) = (*p.coef.get(depth)?, *p.coef.get(last)?, p.rhs - dot(p, x));
            let (a2, b2, c2) = (*q.coef.get(depth)?, *q.coef.get(last)?, q.rhs - dot(q, x));
            let det = a1 * b2 - a2 * b1;
            let (y, z) = (c1 * b2 - c2 * b1, a1 * c2 - a2 * c1);
            if y % det == 0 && z % det == 0 && y / det >= 0 && z / det >= 0 {
                *x.get_mut(depth)? = y / det;
                *x.get_mut(last)? = z / det;
                self.record(x);
            }
        } else if depth == last {
            let closing = self
                .caps
                .iter()
                .find(|r| r.coef.get(last).is_some_and(|&c| c > 0))?;
            let c = *closing.coef.get(last)?;
            let rest = closing.rhs - dot(closing, x);
            if rest >= 0 && rest % c == 0 {
                *x.get_mut(last)? = rest / c;
                self.record(x);
            }
        } else {
            for v in 0..=*self.limit.get(depth)? {
                *x.get_mut(depth)? = v;
                if self.caps.iter().any(|r| dot(r, x) > r.rhs) {
                    break;
                }
                self.walk(x, depth + 1)?;
            }
        }
        for v in x.iter_mut().skip(depth) {
            *v = 0;
        }
        Some(())
    }
}

/// The unique assignment that satisfies every rule, found by trying them all.
pub(super) fn search(kinds: usize, rules: &[Rule]) -> Option<Vec<i128>> {
    // Keep every product far inside the i128 range.
    let small = |r: &Rule| {
        r.rhs.abs() <= 1_000_000_000_000_000 && r.coef.iter().all(|c| c.abs() <= 1_000_000_000_000)
    };
    if !rules.iter().all(small) {
        return None;
    }
    let caps: Vec<&Rule> = rules
        .iter()
        .filter(|r| r.op == Op::Eq && r.coef.iter().all(|&c| c >= 0))
        .collect();
    // Every count must be capped by some total, or the search has no end.
    let mut limit = Vec::new();
    for i in 0..kinds {
        let cap = caps
            .iter()
            .filter_map(|r| r.coef.get(i).filter(|&&c| c > 0).map(|&c| r.rhs / c))
            .min()?;
        limit.push(cap);
    }
    let last = kinds.checked_sub(1)?;
    let column = |r: &Rule, i: usize| r.coef.get(i).copied().unwrap_or(0);
    let mut pair = None;
    if let Some(prev) = last.checked_sub(1) {
        for (i, p) in caps.iter().enumerate() {
            for q in caps.iter().skip(i + 1) {
                if pair.is_none()
                    && column(p, prev) * column(q, last) != column(q, prev) * column(p, last)
                {
                    pair = Some((*p, *q));
                }
            }
        }
    }
    let mut search = Search {
        rules,
        caps,
        pair,
        limit,
        steps: 0,
        found: Vec::new(),
    };
    search.walk(&mut vec![0; kinds], 0)?;
    let mut found = search.found;
    let only = found.pop()?;
    found.is_empty().then_some(only)
}
