//! First account locked by a run of failed sign-ins inside a time window.

use super::{count, label, request, set, Doc};

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Time,
    Result,
    Account,
}

#[derive(Default)]
struct Rules<'a> {
    order: Option<[Field; 3]>,
    run: Option<usize>,
    fail: Option<&'a str>,
    /// Longest allowed gap in seconds, and whether that gap itself counts.
    window: Option<(i64, bool)>,
    /// The token of a successful attempt and the run it is said to break.
    pass: Option<(&'a str, &'a str)>,
    wants_time: Option<bool>,
    /// Reply pieces in order: true for the account, false for the time.
    reply: Option<Vec<bool>>,
    seconds: Option<bool>,
}

fn field(word: &str) -> Option<Field> {
    match word.to_ascii_lowercase().as_str() {
        "time" | "timestamp" => Some(Field::Time),
        "result" | "outcome" | "status" => Some(Field::Result),
        "account" | "user" | "username" => Some(Field::Account),
        _ => None,
    }
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    let mut intro = false;
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^(?:below|here|this) is ([a-z' -]+) log$").captures(s) {
            if std::mem::replace(&mut intro, true) || !label(c.get(1)?.as_str()) {
                return None;
            }
        } else if let Some(c) = re!(r"(?i)^each (?:line|row|entry) (?:is|reads|gives|shows) ([a-z]+), ([a-z]+),? (?:and )?([a-z]+)$").captures(s) {
            let at = |i: usize| c.get(i).and_then(|m| field(m.as_str()));
            let order = [at(1)?, at(2)?, at(3)?];
            let all = [Field::Time, Field::Result, Field::Account];
            if !all.iter().all(|f| order.contains(f)) {
                return None;
            }
            set(&mut r.order, order)?;
        } else if let Some(c) = re!(r"(?i)^an? (?:account|user) (?:becomes|is|gets) locked (?:at the moment|as soon as|when|once) its ([a-z0-9]+) most recent attempts are all ([A-Za-z]+) and the oldest of those ([a-z0-9]+) (?:happened|was|came|occurred) (no more than|at most|not more than|less than|under|within) (\d{1,5}) (minute|second|hour)s? (?:before|of|earlier than) the newest$").captures(s) {
            let run = count(c.get(1)?.as_str())?;
            if run != count(c.get(3)?.as_str())? || !(2..=10).contains(&run) {
                return None;
            }
            set(&mut r.run, usize::try_from(run).ok()?)?;
            set(&mut r.fail, c.get(2)?.as_str())?;
            let scale = match c.get(6)?.as_str().to_ascii_lowercase().as_str() {
                "second" => 1,
                "minute" => 60,
                _ => 3600,
            };
            let span = c.get(5)?.as_str().parse::<i64>().ok()?.checked_mul(scale)?;
            let bound = c.get(4)?.as_str().to_ascii_lowercase();
            let strict = bound == "less than" || bound == "under";
            set(&mut r.window, (span, !strict))?;
        } else if let Some(c) = re!(r"(?i)^an? ([A-Za-z]+) (?:is an attempt too|counts as an attempt|is also an attempt|still counts as an attempt),? so it (?:breaks|ends|resets|interrupts) a run of ([A-Za-z]+?)s$").captures(s) {
            set(&mut r.pass, (c.get(1)?.as_str(), c.get(2)?.as_str()))?;
        } else if re!(r"(?i)^(?:lines|rows|entries|attempts) (?:belonging to|for|from|by|of) other (?:accounts|users) (?:have no effect on|do not affect|don't affect|never affect) an? (?:account|user)'s run$").is_match(s) {
        } else if let Some(c) = re!(r"(?i)^which (?:account|user) (?:is|gets|becomes) locked first(,? and (?:at what time|when))?$").captures(s) {
            set(&mut r.wants_time, c.get(1).is_some())?;
        } else if let Some(c) = request(s).and_then(|body| re!(r"(?i)^(account|user|HH:MM:SS|HH:MM) (account|user|HH:MM:SS|HH:MM)$").captures(body)) {
            let (a, b) = (c.get(1)?.as_str(), c.get(2)?.as_str());
            let (first, second) = (!a.contains(':'), !b.contains(':'));
            if first == second {
                return None;
            }
            set(&mut r.reply, vec![first, second])?;
            let stamp = if first { b } else { a };
            if stamp != "HH:MM:SS" && stamp != "HH:MM" {
                return None;
            }
            set(&mut r.seconds, stamp.len() == 8)?;
        } else if request(s).is_some_and(|body| re!(r"(?i)^the (?:account|user)(?: name)?$").is_match(body)) {
            set(&mut r.reply, vec![true])?;
        } else {
            return None;
        }
    }
    intro.then_some(r)
}

/// Seconds since midnight for HH:MM or HH:MM:SS.
fn clock(text: &str, seconds: bool) -> Option<i64> {
    let c = re!(r"^(\d{2}):(\d{2})(?::(\d{2}))?$").captures(text)?;
    if c.get(3).is_some() != seconds {
        return None;
    }
    let part = |i: usize| c.get(i).map_or(Some(0), |m| m.as_str().parse::<i64>().ok());
    let (h, m, s) = (part(1)?, part(2)?, part(3)?);
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let (order, run, fail, (span, inclusive)) = (r.order?, r.run?, r.fail?, r.window?);
    let reply = r.reply?;
    if r.pass
        .is_some_and(|(pass, broken)| broken != fail || pass == fail)
    {
        return None;
    }
    let pass = r.pass.map(|(pass, _)| pass);
    // The reply must give exactly what the question asks for.
    if r.wants_time? != (reply.len() == 2) {
        return None;
    }
    let seconds = r.seconds.unwrap_or_else(|| {
        doc.rows
            .first()
            .is_some_and(|row| row.matches(':').count() == 2)
    });
    let mut history: Vec<(&str, Vec<(i64, bool)>)> = Vec::new();
    let mut locked: Option<(&str, &str)> = None;
    let mut previous = -1;
    for row in &doc.rows {
        let cells: Vec<&str> = row.split_whitespace().collect();
        if cells.len() != 3 {
            return None;
        }
        let pick = |f: Field| {
            order
                .iter()
                .position(|o| *o == f)
                .and_then(|i| cells.get(i).copied())
        };
        let (stamp, result, account) = (
            pick(Field::Time)?,
            pick(Field::Result)?,
            pick(Field::Account)?,
        );
        let at = clock(stamp, seconds)?;
        if at < previous
            || !account
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-@".contains(&b))
        {
            return None;
        }
        previous = at;
        let failed = if result == fail {
            true
        } else if Some(result) == pass {
            false
        } else {
            return None;
        };
        let slot = match history.iter().position(|(name, _)| *name == account) {
            Some(i) => i,
            None => {
                history.push((account, Vec::new()));
                history.len() - 1
            }
        };
        let attempts = &mut history.get_mut(slot)?.1;
        attempts.push((at, failed));
        if locked.is_none() && attempts.len() >= run {
            let recent = attempts.get(attempts.len() - run..)?;
            let gap = at - recent.first()?.0;
            if recent.iter().all(|(_, f)| *f) && (gap < span || (inclusive && gap == span)) {
                locked = Some((account, stamp));
            }
        }
    }
    let (account, stamp) = locked?;
    let parts: Vec<&str> = reply
        .iter()
        .map(|is_account| if *is_account { account } else { stamp })
        .collect();
    Some(parts.join(" "))
}
