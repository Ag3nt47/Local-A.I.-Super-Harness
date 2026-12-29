//! Timing of tasks with prerequisites: earliest finishes, the chain of work
//! after each task, and the shortest timetable for a few shared workers.
use std::collections::HashMap;

/// The search over worker timetables is exhaustive, so it is kept small.
const MAX_SHARED_TASKS: usize = 10;
const MAX_STEPS: u32 = 20_000;

/// Earliest start and finish of every task, or `None` on a cycle.
pub(super) fn earliest(lengths: &[u64], needs: &[u32]) -> Option<(Vec<u64>, Vec<u64>)> {
    let total = lengths.len();
    let mut start = vec![0u64; total];
    let mut finish: Vec<Option<u64>> = vec![None; total];
    for _ in 0..total {
        for at in 0..total {
            if finish.get(at)?.is_some() {
                continue;
            }
            let mut ready = Some(0u64);
            for before in 0..total {
                if needs.get(at)? & (1 << before) != 0 {
                    ready = ready.zip(*finish.get(before)?).map(|(a, b)| a.max(b));
                }
            }
            if let Some(ready) = ready {
                *start.get_mut(at)? = ready;
                *finish.get_mut(at)? = Some(ready.checked_add(*lengths.get(at)?)?);
            }
        }
    }
    let finish: Vec<u64> = finish.into_iter().collect::<Option<_>>()?;
    Some((start, finish))
}

/// The longest chain of work that must follow each task.
pub(super) fn longest_after(lengths: &[u64], needs: &[u32], start: &[u64]) -> Option<Vec<u64>> {
    let total = lengths.len();
    // Later-starting tasks are settled first, so successors come before.
    let mut order: Vec<usize> = (0..total).collect();
    order.sort_by_key(|at| std::cmp::Reverse(start.get(*at).copied()));
    let mut after = vec![0u64; total];
    for at in order {
        let tail = after.get(at)?.checked_add(*lengths.get(at)?)?;
        for before in 0..total {
            if needs.get(at)? & (1 << before) != 0 {
                let slot = after.get_mut(before)?;
                *slot = (*slot).max(tail);
            }
        }
    }
    Some(after)
}

/// The least time in which `workers` interchangeable workers can finish
/// every task, each task being done by one worker without a break.
pub(super) fn shared(lengths: &[u64], needs: &[u32], workers: usize) -> Option<u64> {
    if lengths.len() > MAX_SHARED_TASKS || needs.len() != lengths.len() {
        return None;
    }
    let mut search = Timetable {
        lengths,
        needs,
        workers,
        known: HashMap::new(),
        steps: 0,
    };
    search.least(0, &[])
}

/// Exhaustive search over timetables in which a task starts only at time
/// zero or when another task ends; some best timetable always has that form.
struct Timetable<'a> {
    lengths: &'a [u64],
    needs: &'a [u32],
    workers: usize,
    known: HashMap<(u32, Vec<(usize, u64)>), u64>,
    steps: u32,
}

impl Timetable<'_> {
    /// Least time still needed when `done` tasks are over and `running`
    /// holds the tasks in progress with their remaining time.
    fn least(&mut self, done: u32, running: &[(usize, u64)]) -> Option<u64> {
        let total = self.lengths.len();
        if done.count_ones() as usize == total {
            return Some(0);
        }
        let key = (done, running.to_vec());
        if let Some(found) = self.known.get(&key) {
            return Some(*found);
        }
        let started = running.iter().fold(done, |set, (at, _)| set | 1 << at);
        let ready: Vec<usize> = (0..total)
            .filter(|at| started & (1 << at) == 0)
            .filter(|at| self.needs.get(*at).is_some_and(|need| need & !done == 0))
            .collect();
        let idle = self.workers.checked_sub(running.len())?;
        let mut least: Option<u64> = None;
        // Leaving a worker idle can pay off, so every choice is tried.
        for pick in 0u32..1 << ready.len() {
            let picked = pick.count_ones() as usize;
            if picked > idle {
                continue;
            }
            let mut now = running.to_vec();
            let mut waiting_least = u64::MAX;
            for (bit, at) in ready.iter().enumerate() {
                let length = *self.lengths.get(*at)?;
                if pick & (1 << bit) != 0 {
                    now.push((*at, length));
                } else {
                    waiting_least = waiting_least.min(length);
                }
            }
            let Some(step) = now.iter().map(|(_, left)| *left).min() else {
                continue;
            };
            // A spare worker could finish a waiting task before anything
            // else ends, so holding that task back is never better.
            if picked < idle && waiting_least <= step {
                continue;
            }
            self.steps += 1;
            if self.steps > MAX_STEPS {
                return None;
            }
            let mut over = done;
            let mut next = Vec::with_capacity(now.len());
            for (at, left) in now {
                if left == step {
                    over |= 1 << at;
                } else {
                    next.push((at, left - step));
                }
            }
            next.sort_unstable();
            let all = step.checked_add(self.least(over, &next)?)?;
            least = Some(least.map_or(all, |old| old.min(all)));
        }
        let least = least?;
        self.known.insert(key, least);
        Some(least)
    }
}
