//! First account shut out by a run of failed attempts inside a time window.

use super::lockout_rules::{read_rules, Edge};
use super::Doc;

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.first().is_some_and(|row| {
        let cells: Vec<&str> = row.split_whitespace().collect();
        cells.len() == 3 && cells.iter().any(|c| clock(c).is_some())
    })
}

/// Seconds since midnight for HH:MM or HH:MM:SS, and whether seconds show.
fn clock(text: &str) -> Option<(i64, bool)> {
    let part = |at: usize| -> Option<i64> {
        let digits = text.get(at..at + 2)?;
        digits
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let colon = |at: usize| text.as_bytes().get(at) == Some(&b':');
    let (h, m) = (part(0)?, part(3)?);
    let (s, seconds) = match text.len() {
        5 => (0, false),
        8 if colon(5) => (part(6)?, true),
        _ => return None,
    };
    (colon(2) && h < 24 && m < 60 && s < 60).then_some((h * 3600 + m * 60 + s, seconds))
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let mut rows: Vec<Vec<&str>> = Vec::new();
    for row in &doc.rows {
        let cells: Vec<&str> = row.split_whitespace().collect();
        if cells.len() != 3 {
            return None;
        }
        rows.push(cells);
    }
    let is_time = |at: usize| {
        rows.iter()
            .all(|r| r.get(at).is_some_and(|c| clock(c).is_some()))
    };
    let time_at = (0..3).find(|at| is_time(*at))?;
    if (0..3).filter(|at| is_time(*at)).count() != 1 {
        return None;
    }
    // The result column holds a few upper-case words; the other holds names.
    let wordy = |at: usize| {
        let mut seen: Vec<&str> = Vec::new();
        for row in &rows {
            let cell = row.get(at).copied().unwrap_or("");
            if !seen.contains(&cell) {
                seen.push(cell);
            }
        }
        let shouted = seen
            .iter()
            .all(|c| c.len() >= 2 && c.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'));
        (shouted && seen.len() <= 2).then_some(seen)
    };
    let others: Vec<usize> = (0..3).filter(|at| *at != time_at).collect();
    let [a, b] = others.as_slice() else {
        return None;
    };
    let (result_at, account_at, results) = match (wordy(*a), wordy(*b)) {
        (Some(seen), None) => (*a, *b, seen),
        (None, Some(seen)) => (*b, *a, seen),
        _ => return None,
    };
    let r = read_rules(doc, time_at, &results)?;
    // The reply must give exactly what the question asks for.
    if r.wants_time != (r.reply.len() == 2) {
        return None;
    }
    let trace = |edge_counts: bool| -> Option<Option<(&str, &str)>> {
        let mut history: Vec<(&str, Vec<(i64, bool)>)> = Vec::new();
        let mut locked = None;
        let mut previous = -1;
        for row in &rows {
            let (stamp, result, account) = (
                *row.get(time_at)?,
                *row.get(result_at)?,
                *row.get(account_at)?,
            );
            let (at, seconds) = clock(stamp)?;
            let named = account
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-@".contains(&b));
            if at < previous || !named || r.seconds.is_some_and(|s| s != seconds) {
                return None;
            }
            previous = at;
            let slot = match history.iter().position(|(name, _)| *name == account) {
                Some(i) => i,
                None => {
                    history.push((account, Vec::new()));
                    history.len() - 1
                }
            };
            let attempts = &mut history.get_mut(slot)?.1;
            attempts.push((at, result == r.fail));
            if locked.is_none() && attempts.len() >= r.run {
                let recent = attempts.get(attempts.len() - r.run..)?;
                let gap = at - recent.first()?.0;
                let inside = r
                    .window
                    .is_none_or(|(span, _)| gap < span || (edge_counts && gap == span));
                if recent.iter().all(|(_, failed)| *failed) && inside {
                    locked = Some((account, stamp));
                }
            }
        }
        Some(locked)
    };
    let locked = match r.window {
        Some((_, Edge::Excluded)) => trace(false)?,
        Some((_, Edge::Unclear)) => {
            let loose = trace(true)?;
            if loose != trace(false)? {
                return None;
            }
            loose
        }
        _ => trace(true)?,
    };
    let (account, stamp) = locked?;
    let parts: Vec<&str> = r
        .reply
        .iter()
        .map(|is_account| if *is_account { account } else { stamp })
        .collect();
    Some(parts.join(r.joiner))
}
