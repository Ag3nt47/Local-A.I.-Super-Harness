//! Positions of vehicles that run at fixed speeds between timed halts.

use super::common::Q;

pub(super) struct Train {
    pub(super) from: usize,
    pub(super) leaves: i128,
    /// Distance covered per minute.
    pub(super) speed: Q,
    /// Distance from its own start, minutes stopped, new speed if one is given.
    pub(super) halts: Vec<(Q, Q, Option<Q>)>,
    pub(super) nonstop: bool,
}

/// Where a vehicle is from each moment its speed changes, and when it arrives.
pub(super) struct Path {
    pub(super) steps: Vec<(Q, Q, Q)>,
    pub(super) arrives: Q,
}

impl Path {
    pub(super) fn of(train: &Train, length: Q) -> Option<Path> {
        let mut halts = train.halts.clone();
        halts.sort();
        let (mut at, mut covered, mut speed) = (Q::int(train.leaves)?, Q::ZERO, train.speed);
        let mut steps = vec![(at, covered, speed)];
        for (mark, pause, onward) in halts {
            if mark <= covered || mark >= length {
                return None;
            }
            at = at.plus(mark.minus(covered)?.over(speed)?)?;
            steps.push((at, mark, Q::ZERO));
            at = at.plus(pause)?;
            (covered, speed) = (mark, onward.unwrap_or(speed));
            steps.push((at, mark, speed));
        }
        let arrives = at.plus(length.minus(covered)?.over(speed)?)?;
        Some(Path { steps, arrives })
    }

    /// Distance from the start at a moment before arrival.
    fn covered(&self, at: Q) -> Option<Q> {
        let mut place = Q::ZERO;
        for &(from, mark, speed) in &self.steps {
            if from > at {
                break;
            }
            place = mark.plus(speed.times(at.minus(from)?)?)?;
        }
        Some(place)
    }

    fn moving(&self, at: Q) -> bool {
        let current = self.steps.iter().rev().find(|s| s.0 <= at);
        current.is_some_and(|s| s.2.positive())
    }
}

/// The one moment at which two vehicles from opposite ends are at the same spot.
pub(super) fn passing(one: &Path, other: &Path, length: Q) -> Option<Q> {
    let begin = one.steps.first()?.0.max(other.steps.first()?.0);
    let end = one.arrives.min(other.arrives);
    let gap = |at: Q| length.minus(one.covered(at)?)?.minus(other.covered(at)?);
    if begin >= end || !gap(begin)?.positive() {
        return None;
    }
    let mut marks: Vec<Q> = one.steps.iter().chain(&other.steps).map(|s| s.0).collect();
    marks.push(end);
    marks.retain(|m| *m > begin && *m <= end);
    marks.sort();
    let mut before = begin;
    for mark in marks {
        let (open, shut) = (gap(before)?, gap(mark)?);
        if shut.positive() {
            before = mark;
            continue;
        }
        // Between two marks both speeds are fixed, so the gap closes evenly.
        let closing = open.minus(shut)?.over(mark.minus(before)?)?;
        let at = before.plus(open.over(closing)?)?;
        let (a, b) = (one.covered(at)?, other.covered(at)?);
        // Two vehicles standing at the same spot have no single passing moment.
        let stuck = !one.moving(at) && !other.moving(at);
        if !a.positive() || !b.positive() || at >= end || stuck {
            return None;
        }
        return Some(at);
    }
    None
}
