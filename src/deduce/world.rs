//! The shared search: people take one value from each category, every
//! arrangement is tried and the clues are checked against each.

/// Someone named directly, or whoever holds a value of a category.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Who {
    Person(usize),
    Holder(usize, usize),
}

/// How the distance between two positions is measured.
#[derive(Clone, Copy, Debug)]
pub(super) enum Span {
    /// First minus second.
    Signed,
    /// Distance along a line.
    Apart,
    /// Steps clockwise from the second to the first.
    Round,
    /// Shorter way round a circle.
    RoundApart,
}

/// A condition on an arrangement. Positions are the values of category 0.
#[derive(Debug)]
pub(super) enum Clue {
    Has(Who, usize, usize),
    Same(Who, Who),
    /// The position is one of the set bits.
    At(Who, u32),
    Gap {
        a: Who,
        b: Who,
        lo: i32,
        hi: i32,
        span: Span,
    },
    /// `ka` times the number of `a` plus `kb` times the number of `b`
    /// lies in the range. Numbers are positions counted from one.
    Sum {
        a: Who,
        b: Who,
        ka: i32,
        kb: i32,
        lo: i32,
        hi: i32,
    },
    Not(Box<Clue>),
    All(Vec<Clue>),
    Any(Vec<Clue>),
}

impl Clue {
    pub(super) fn not(self) -> Clue {
        Clue::Not(Box::new(self))
    }

    pub(super) fn when(self, negated: bool) -> Clue {
        if negated {
            self.not()
        } else {
            self
        }
    }

    /// `a` is exactly `steps` positions after `b`.
    pub(super) fn after(a: Who, b: Who, steps: i32) -> Clue {
        Clue::Gap {
            a,
            b,
            lo: steps,
            hi: steps,
            span: Span::Signed,
        }
    }

    /// `a` is anywhere after `b`.
    pub(super) fn later(a: Who, b: Who) -> Clue {
        Clue::Gap {
            a,
            b,
            lo: 1,
            hi: i32::MAX,
            span: Span::Signed,
        }
    }

    // The last category a clue reads, so it is checked as early as possible.
    fn level(&self) -> usize {
        let of = |who: &Who| match who {
            Who::Person(_) => 0,
            Who::Holder(cat, _) => *cat,
        };
        match self {
            Clue::Has(who, cat, _) => of(who).max(*cat),
            Clue::Same(a, b) => of(a).max(of(b)),
            Clue::At(who, _) => of(who),
            Clue::Gap { a, b, .. } | Clue::Sum { a, b, .. } => of(a).max(of(b)),
            Clue::Not(inner) => inner.level(),
            Clue::All(list) | Clue::Any(list) => list.iter().map(Clue::level).max().unwrap_or(0),
        }
    }

    fn sound(&self, n: usize, cats: usize) -> bool {
        let who = |who: &Who| match who {
            Who::Person(p) => *p < n,
            Who::Holder(cat, value) => *cat < cats && *value < n,
        };
        match self {
            Clue::Has(w, cat, value) => who(w) && *cat < cats && *value < n,
            Clue::Same(a, b) | Clue::Gap { a, b, .. } | Clue::Sum { a, b, .. } => who(a) && who(b),
            Clue::At(w, _) => who(w),
            Clue::Not(inner) => inner.sound(n, cats),
            Clue::All(list) | Clue::Any(list) => list.iter().all(|c| c.sound(n, cats)),
        }
    }
}

/// One arrangement, possibly still being filled in: `value[cat][person]`
/// and its inverse `holder[cat][value]`, with `UNSET` where nothing is yet.
pub(super) struct World {
    n: usize,
    value: Vec<Vec<usize>>,
    holder: Vec<Vec<usize>>,
}

const UNSET: usize = usize::MAX;

impl World {
    pub(super) fn person(&self, who: Who) -> Option<usize> {
        match who {
            Who::Person(p) => Some(p),
            Who::Holder(cat, value) => self.holder(cat, value),
        }
    }

    pub(super) fn value(&self, cat: usize, person: usize) -> Option<usize> {
        self.value
            .get(cat)?
            .get(person)
            .copied()
            .filter(|v| *v != UNSET)
    }

    pub(super) fn holder(&self, cat: usize, value: usize) -> Option<usize> {
        self.holder
            .get(cat)?
            .get(value)
            .copied()
            .filter(|p| *p != UNSET)
    }

    fn place(&self, who: Who) -> Option<i32> {
        let at = self.value(0, self.person(who)?)?;
        i32::try_from(at).ok()
    }

    fn set(&mut self, cat: usize, person: usize, value: usize, on: bool) {
        let slots = (self.value.get_mut(cat), self.holder.get_mut(cat));
        if let (Some(values), Some(holders)) = slots {
            if let (Some(v), Some(h)) = (values.get_mut(person), holders.get_mut(value)) {
                (*v, *h) = if on { (value, person) } else { (UNSET, UNSET) };
            }
        }
    }

    // Whether a clue holds; `None` while it depends on someone not yet
    // placed. A complete arrangement always gives an answer.
    fn check(&self, clue: &Clue) -> Option<bool> {
        match clue {
            Clue::Has(who, cat, value) => {
                let person = self.person(*who)?;
                match self.holder(*cat, *value) {
                    Some(holder) => Some(holder == person),
                    None => self.value(*cat, person).map(|_| false),
                }
            }
            Clue::Same(a, b) => Some(self.person(*a)? == self.person(*b)?),
            Clue::At(who, set) => self.place(*who).map(|at| set >> at & 1 == 1),
            Clue::Gap { a, b, lo, hi, span } => {
                let (a, b) = (self.place(*a)?, self.place(*b)?);
                let n = i32::try_from(self.n).unwrap_or(1).max(1);
                let round = (a - b).rem_euclid(n);
                let gap = match span {
                    Span::Signed => a - b,
                    Span::Apart => (a - b).abs(),
                    Span::Round => round,
                    Span::RoundApart => round.min(n - round),
                };
                Some((*lo..=*hi).contains(&gap))
            }
            Clue::Sum {
                a,
                b,
                ka,
                kb,
                lo,
                hi,
            } => {
                let (a, b) = (self.place(*a)? + 1, self.place(*b)? + 1);
                let sum = i64::from(*ka) * i64::from(a) + i64::from(*kb) * i64::from(b);
                Some((i64::from(*lo)..=i64::from(*hi)).contains(&sum))
            }
            Clue::Not(inner) => self.check(inner).map(|held| !held),
            Clue::All(list) => self.fold(list, false),
            Clue::Any(list) => self.fold(list, true),
        }
    }

    // "All" ends early on a false part and "any" on a true one; otherwise
    // the result is open as long as any part is.
    fn fold(&self, list: &[Clue], ends: bool) -> Option<bool> {
        let mut open = false;
        for clue in list {
            match self.check(clue) {
                Some(held) if held == ends => return Some(ends),
                Some(_) => {}
                None => open = true,
            }
        }
        (!open).then_some(!ends)
    }
}

struct Search<'a, T, V> {
    world: World,
    cats: usize,
    levels: Vec<Vec<&'a Clue>>,
    view: V,
    budget: u32,
    found: Option<T>,
    failed: bool,
}

impl<T: PartialEq, V: Fn(&World) -> Option<T>> Search<'_, T, V> {
    // Gives the next person a value, dropping a branch as soon as a clue
    // of this category is known to fail.
    fn fill(&mut self, cat: usize, person: usize, used: u32) {
        let n = self.world.n;
        if person == n {
            if cat + 1 < self.cats {
                return self.fill(cat + 1, 0, 0);
            }
            // Every arrangement that fits must give the same reply.
            match ((self.view)(&self.world), &self.found) {
                (Some(seen), None) => self.found = Some(seen),
                (Some(seen), Some(first)) if seen == *first => {}
                _ => self.failed = true,
            }
            return;
        }
        for value in (0..n).filter(|value| used >> value & 1 == 0) {
            if self.failed || self.budget == 0 {
                self.failed = true;
                return;
            }
            self.budget -= 1;
            self.world.set(cat, person, value, true);
            let broken = |clue: &&Clue| self.world.check(clue) == Some(false);
            if !self
                .levels
                .get(cat)
                .is_some_and(|clues| clues.iter().any(broken))
            {
                self.fill(cat, person + 1, used | 1 << value);
            }
            self.world.set(cat, person, value, false);
        }
    }
}

/// The reply that every arrangement satisfying the clues agrees on. `None`
/// when nothing fits, when arrangements disagree or when the search is too
/// large to finish quickly.
pub(super) fn decide<T: PartialEq>(
    n: usize,
    cats: usize,
    clues: &[Clue],
    view: impl Fn(&World) -> Option<T>,
) -> Option<T> {
    let sized = (2..=8).contains(&n) && (1..=3).contains(&cats);
    if !sized || !clues.iter().all(|c| c.sound(n, cats)) {
        return None;
    }
    let mut levels: Vec<Vec<&Clue>> = vec![Vec::new(); cats];
    for clue in clues {
        levels.get_mut(clue.level())?.push(clue);
    }
    let table = || vec![vec![UNSET; n]; cats];
    let mut search = Search {
        world: World {
            n,
            value: table(),
            holder: table(),
        },
        cats,
        levels,
        view,
        budget: 100_000,
        found: None,
        failed: false,
    };
    search.fill(0, 0, 0);
    search.found.filter(|_| !search.failed)
}
