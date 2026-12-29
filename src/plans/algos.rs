//! The exact searches behind the packing and choosing tools, apart from
//! any reading of the question.

const MAX_PACKED: usize = 15;
const MAX_AMOUNT: usize = 10_000;
const MAX_COINS: usize = 12;
const MAX_LIMIT: usize = 2_000;

/// Fewest containers by trying every subset of items: each set of items is
/// scored by containers used and, among equals, the room left in the last.
pub(super) fn pack(sizes: &[u64], room: u64) -> Option<u64> {
    let total = sizes.len();
    if total == 0 || total > MAX_PACKED || sizes.iter().any(|size| *size == 0 || *size > room) {
        return None;
    }
    let mut best: Vec<Option<(u64, u64)>> = vec![None; 1 << total];
    *best.first_mut()? = Some((1, 0));
    for set in 0..best.len() {
        let Some((used, filled)) = best.get(set).copied().flatten() else {
            continue;
        };
        for (at, size) in sizes.iter().enumerate() {
            if set & (1 << at) != 0 {
                continue;
            }
            let fits = filled.checked_add(*size).filter(|sum| *sum <= room);
            let next = match fits {
                Some(sum) => (used, sum),
                None => (used + 1, *size),
            };
            let slot = best.get_mut(set | 1 << at)?;
            if slot.is_none_or(|old| next < old) {
                *slot = Some(next);
            }
        }
    }
    best.last().copied().flatten().map(|(used, _)| used)
}

/// The fewest coins that make the amount, and that choice when no other
/// choice of as few coins exists.
pub(super) fn change(values: &[u64], amount: usize) -> Option<(u32, Option<Vec<u64>>)> {
    if amount == 0 || amount > MAX_AMOUNT || values.is_empty() || values.len() > MAX_COINS {
        return None;
    }
    // fewest[a] is the least number of coins for a, with how many
    // different selections reach it (capped at two).
    let mut fewest: Vec<Option<(u32, u8)>> = vec![None; amount + 1];
    *fewest.first_mut()? = Some((0, 1));
    let mut took: Vec<Vec<bool>> = Vec::with_capacity(values.len());
    for (at, value) in values.iter().enumerate() {
        let value = usize::try_from(*value).ok().filter(|value| *value > 0)?;
        if values.iter().take(at).any(|other| *other as usize == value) {
            return None;
        }
        let mut used = vec![false; amount + 1];
        for sum in value..=amount {
            let Some((coins, ways)) = fewest.get(sum - value).copied().flatten() else {
                continue;
            };
            let with = (coins + 1, ways);
            let slot = fewest.get_mut(sum)?;
            match *slot {
                Some((old, _)) if old < with.0 => {}
                Some((old, other)) if old == with.0 => {
                    *slot = Some((old, other.saturating_add(ways).min(2)));
                }
                _ => {
                    *slot = Some(with);
                    *used.get_mut(sum)? = true;
                }
            }
        }
        took.push(used);
    }
    let (coins, ways) = fewest.last().copied().flatten()?;
    if ways != 1 {
        return Some((coins, None));
    }
    // With a single best selection there are no ties along the way back.
    let mut chosen = Vec::new();
    let mut left = amount;
    for (value, used) in values.iter().zip(&took).rev() {
        let value = *value as usize;
        while left >= value && *used.get(left)? {
            chosen.push(value as u64);
            left -= value;
        }
    }
    (left == 0 && chosen.len() == coins as usize).then_some((coins, Some(chosen)))
}

/// The greatest total worth within the limit, and the goods that reach it
/// when exactly one selection does.
pub(super) fn fill(goods: &[Good], limit: usize) -> Option<(u64, Option<Vec<usize>>)> {
    if limit == 0 || limit > MAX_LIMIT || goods.iter().any(|g| g.weight == 0 || g.worth == 0) {
        return None;
    }
    // rows[i][w]: best worth of a selection from the first i goods that
    // weighs exactly w, with how many selections reach it (capped at two).
    let mut rows: Vec<Vec<Option<(u64, u8)>>> = Vec::with_capacity(goods.len() + 1);
    let mut first = vec![None; limit + 1];
    *first.first_mut()? = Some((0, 1));
    rows.push(first);
    for good in goods {
        let before = rows.last()?;
        let mut row = before.clone();
        for weight in good.weight..=limit {
            let Some((worth, ways)) = before.get(weight - good.weight).copied().flatten() else {
                continue;
            };
            let with = (worth.checked_add(good.worth)?, ways);
            let slot = row.get_mut(weight)?;
            *slot = match *slot {
                Some((old, _)) if old > with.0 => continue,
                Some((old, other)) if old == with.0 => {
                    Some((old, other.saturating_add(ways).min(2)))
                }
                _ => Some(with),
            };
        }
        rows.push(row);
    }
    let last = rows.last()?;
    let best = last.iter().flatten().map(|(worth, _)| *worth).max()?;
    let mut tops = last.iter().enumerate().filter_map(|(weight, cell)| {
        cell.filter(|(worth, _)| *worth == best)
            .map(|c| (weight, c.1))
    });
    let (mut weight, ways) = tops.next()?;
    if ways != 1 || tops.next().is_some() {
        return Some((best, None));
    }
    // A single best selection leaves no ties when walking back.
    let mut chosen = Vec::new();
    for (at, good) in goods.iter().enumerate().rev() {
        let here = rows.get(at + 1)?.get(weight).copied().flatten()?;
        let without = rows.get(at)?.get(weight).copied().flatten();
        if without.is_none_or(|(worth, _)| worth != here.0) {
            chosen.push(at);
            weight = weight.checked_sub(good.weight)?;
        }
    }
    (weight == 0).then_some((best, Some(chosen)))
}

pub(super) struct Good {
    pub(super) name: String,
    pub(super) weight: usize,
    pub(super) worth: u64,
}

/// How many routes of unit steps along the two axes lead from the origin
/// to the far corner of a grid, never touching a closed point.
pub(super) fn lattice_paths(wide: usize, high: usize, shut: &[(usize, usize)]) -> Option<u128> {
    if wide > 40 || high > 40 || wide + high == 0 {
        return None;
    }
    // ways[x] holds the count for the point x steps along in the row being
    // filled; a closed point counts zero.
    let mut ways = vec![0u128; wide + 1];
    for y in 0..=high {
        let mut behind = 0u128;
        for (x, slot) in ways.iter_mut().enumerate() {
            let count = if (x, y) == (0, 0) {
                1
            } else if shut.contains(&(x, y)) {
                0
            } else {
                slot.checked_add(behind)?
            };
            *slot = count;
            behind = count;
        }
    }
    ways.last().copied()
}

/// The fewest fillings, emptyings and pourings after which a jug holds
/// the wanted amount: any jug, or the one named by `target`.
pub(super) fn jug_moves(sizes: &[usize], wanted: usize, target: Option<usize>) -> Option<u32> {
    const MAX_STATES: usize = 40_000;
    // A state is the amount in each jug, numbered in mixed radix.
    let mut states = 1usize;
    for size in sizes {
        states = states.checked_mul(size.checked_add(1)?)?;
    }
    if states > MAX_STATES || sizes.is_empty() || sizes.contains(&0) || wanted == 0 {
        return None;
    }
    let code = |levels: &[usize]| {
        levels
            .iter()
            .zip(sizes)
            .fold(0usize, |code, (level, size)| code * (size + 1) + level)
    };
    let mut moves_to: Vec<Option<u32>> = vec![None; states];
    let mut queue = std::collections::VecDeque::new();
    let start = vec![0usize; sizes.len()];
    *moves_to.get_mut(code(&start))? = Some(0);
    queue.push_back(start);
    while let Some(levels) = queue.pop_front() {
        let so_far = moves_to.get(code(&levels)).copied().flatten()?;
        let reached = match target {
            Some(at) => levels.get(at) == Some(&wanted),
            None => levels.contains(&wanted),
        };
        if reached {
            return Some(so_far);
        }
        let mut next = Vec::new();
        for (at, (level, size)) in levels.iter().zip(sizes).enumerate() {
            if level < size {
                let mut after = levels.clone();
                *after.get_mut(at)? = *size;
                next.push(after);
            }
            if *level > 0 {
                let mut after = levels.clone();
                *after.get_mut(at)? = 0;
                next.push(after);
            }
            for (into, (other, room)) in levels.iter().zip(sizes).enumerate() {
                let moved = (*level).min(room.checked_sub(*other)?);
                if into != at && moved > 0 {
                    let mut after = levels.clone();
                    *after.get_mut(at)? = level - moved;
                    *after.get_mut(into)? = other + moved;
                    next.push(after);
                }
            }
        }
        for after in next {
            let slot = moves_to.get_mut(code(&after))?;
            if slot.is_none() {
                *slot = Some(so_far + 1);
                queue.push_back(after);
            }
        }
    }
    None
}
