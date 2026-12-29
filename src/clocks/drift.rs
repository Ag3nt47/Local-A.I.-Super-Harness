//! Clocks that gain or lose time at a steady rate after being set right.

use super::common::{hhmm, Form, Q};
use super::dials::{case, dials, Dial, ASSUMED, ROLES, UNSOUND};
use super::read::{grounded, scan, timed, Found, Item, Kind, Line, Problem, Scan, Val};

struct Wall {
    dials: Vec<Dial>,
    /// True time of the latest thing that happened.
    now: Option<Q>,
    /// The clock last put right again.
    reset: Option<usize>,
    asked: Option<Q>,
    headcount: Option<i128>,
}

impl Wall {
    fn mention(&self, line: &Line, at: usize) -> Found {
        let tok = line.toks.get(at)?;
        let text = tok.text.as_str();
        let next = line.text(at + 1);
        let found =
            |index: usize, len: usize| Some(('C', len, Val::N(i128::try_from(index).ok()?)));
        let labelled = |word: &str| self.dials.iter().position(|d| d.label && d.name == word);
        if case(text) {
            if let Some(index) = labelled(next) {
                return found(index, 2);
            }
            // "the clock" is clear only when there is just one.
            return match self.dials.len() {
                1 if matches!(
                    line.before(at),
                    "the" | "this" | "that" | "a" | "an" | "my" | "her" | "his"
                ) =>
                {
                    found(0, 1)
                }
                _ => None,
            };
        }
        if let Some(index) = self
            .dials
            .iter()
            .position(|d| !d.label && !d.name.is_empty() && d.name == text)
        {
            if case(next) || next == "one" {
                return found(index, 2);
            }
        }
        if let Some(index) = labelled(text).filter(|_| tok.cap || tok.kind != Kind::Word) {
            // "A" at the start of a sentence is a label only before a verb.
            let verbs = [
                "gains", "loses", "runs", "shows", "reads", "is", "alone", "was", "displays",
            ];
            if tok.first && text == "a" && !verbs.contains(&next) {
                return None;
            }
            return found(index, 1);
        }
        (text == "it").then_some(('P', 1, Val::None))
    }

    /// "every true hour", "per day", "an hour of real time": the stretch of
    /// true time a gain or loss is counted over, in minutes.
    fn unit(line: &Line, at: usize) -> Found {
        let tok = line.toks.get(at)?;
        let mut next = at + 1;
        let minutes = if tok.kind != Kind::Word && tok.text == "an hour" {
            60
        } else if matches!(tok.text.as_str(), "every" | "each" | "per" | "a" | "an") {
            if matches!(
                line.text(next),
                "true" | "real" | "actual" | "full" | "whole" | "elapsed" | "correct"
            ) {
                next += 1;
            }
            next += 1;
            match line.text(next - 1) {
                "hour" => 60,
                "day" => 1440,
                _ => return None,
            }
        } else {
            return None;
        };
        let truly = matches!(line.text(next + 1), "true" | "real" | "actual" | "correct");
        if line.text(next) == "of" && truly && line.text(next + 2) == "time" {
            next += 3;
        } else if line.text(next) == "that" && matches!(line.text(next + 1), "passes" | "elapses") {
            next += 2;
        } else if line.text(next) == "that"
            && line.text(next + 1) == "goes"
            && line.text(next + 2) == "by"
        {
            next += 3;
        }
        Some(('u', next - at, Val::N(minutes)))
    }

    /// "set to the correct time", "put right again", "reset".
    fn setting(line: &Line, at: usize) -> Found {
        let mut next = at + 1;
        let mut kind = 'S';
        match line.text(at) {
            "set" | "reset" | "corrected" | "synchronised" | "synchronized" => {}
            "put" if line.text(next) == "right" => {}
            // "Someone sets it to the right time": "it" is the only clock.
            "sets" | "resets" | "corrects" => match line.text(next) {
                "it" => (kind, next) = ('s', next + 1),
                "them" | "both" => next += 1,
                _ => return None,
            },
            _ => return None,
        }
        while matches!(
            line.text(next),
            "to" | "the"
                | "correct"
                | "right"
                | "true"
                | "exact"
                | "real"
                | "actual"
                | "time"
                | "correctly"
                | "again"
                | "back"
                | "show"
                | "same"
                | "accurately"
                | "properly"
        ) {
            // "set to 06:10" names a reading; that is not the same as right.
            if line
                .toks
                .get(next + 1)
                .is_some_and(|t| matches!(t.kind, Kind::Clock(_)))
            {
                break;
            }
            next += 1;
        }
        Some((kind, next - at, Val::None))
    }

    fn scan(&self, line: &Line) -> Scan {
        scan(line, ROLES, |at| {
            self.mention(line, at)
                .or_else(|| Wall::setting(line, at))
                .or_else(|| Wall::unit(line, at))
                .or_else(|| timed(line, at))
        })
    }

    /// Which clock an item speaks of; "it" is the clock put right last, or
    /// the only one there is.
    fn dial(&self, item: &Item) -> Option<usize> {
        match item.kind {
            'C' => item.index(),
            _ if self.dials.len() == 1 => Some(0),
            _ => self.reset,
        }
    }

    /// The clocks are all set right once, at the start.
    fn set(&mut self, items: &[Item]) -> Option<()> {
        let at = Q::int(items.iter().find(|m| m.kind == '@')?.n()?)?;
        // "It" can only be the one clock there is.
        let vague = items.iter().any(|m| "Ps".contains(m.kind)) && self.dials.len() != 1;
        if self.now.is_some() || vague {
            return None;
        }
        if let Some(count) = items.iter().find(|m| m.kind == '#') {
            self.headcount = count.n();
        }
        let mut named: Vec<usize> = items
            .iter()
            .filter(|m| m.kind == 'C')
            .filter_map(Item::index)
            .collect();
        named.sort_unstable();
        named.dedup();
        if !named.is_empty() && named.len() != self.dials.len() {
            return None;
        }
        for dial in &mut self.dials {
            (dial.shown, dial.set) = (at, at);
        }
        self.now = Some(at);
        Some(())
    }

    /// "P gains 3 minutes per hour", clock by clock. A clause that names no
    /// clock speaks of the only one.
    fn rates(&mut self, items: &[Item]) -> Option<()> {
        // Rates are stated once, before any clock is put right again.
        if self.reset.is_some() {
            return None;
        }
        let mut at = 0;
        while at < items.len() {
            let end = (at + 1..items.len())
                .find(|i| items.get(*i).is_some_and(|m| "CP".contains(m.kind)))
                .unwrap_or(items.len());
            let clause = items.get(at..end)?;
            let who = match clause.first()? {
                head if "CP".contains(head.kind) => self.dial(head)?,
                _ if self.dials.len() == 1 => 0,
                _ => return None,
            };
            let amount = clause.iter().find(|m| m.kind == 'd')?.q()?;
            let over = clause.iter().find(|m| m.kind == 'u')?.q()?;
            let ways: Vec<bool> = clause
                .iter()
                .filter(|m| "+-".contains(m.kind))
                .map(|m| m.kind == '+')
                .collect();
            let gains = *ways.first()?;
            let drift = amount.over(over)?;
            let pace = if gains {
                Q::ONE.plus(drift)?
            } else {
                Q::ONE.minus(drift)?
            };
            let dial = self.dials.get_mut(who)?;
            // A clock must still run forwards.
            if ways.iter().any(|w| *w != gains)
                || dial.pace.is_some()
                || !pace.positive()
                || !amount.positive()
            {
                return None;
            }
            dial.pace = Some(pace);
            dial.gains = gains;
            at = end;
        }
        Some(())
    }

    /// The true time of "P shows 19:00" or "the true time is 18:00".
    fn instant(&self, items: &[Item]) -> Option<Q> {
        let (head, face) = (items.first()?, items.iter().find(|m| m.kind == 't')?);
        let minutes = face.n()?;
        let fits = match items.last().map(|m| m.kind) {
            Some('m') => minutes < 720,
            Some('p') => (720..1080).contains(&minutes),
            Some('e') => minutes >= 1020,
            _ => true,
        };
        fits.then_some(())?;
        let face = Q::int(minutes)?;
        let at = match head.kind {
            'T' => face,
            _ => {
                let dial = self.dials.get(self.dial(head)?)?;
                dial.set.plus(face.minus(dial.shown)?.over(dial.pace?)?)?
            }
        };
        // Everything happens in order on the day the clocks were set.
        (at >= self.now?).then_some(at)
    }

    fn reads(&self, index: usize, at: Q) -> Option<Q> {
        let dial = self.dials.get(index)?;
        dial.shown.plus(at.minus(dial.set)?.times(dial.pace?)?)
    }

    fn line(&mut self, lines: &[Line], line: &Line, index: usize) -> Option<()> {
        let found = self.scan(line);
        // "What time is shown by ..." asks for a reading; elsewhere the word
        // would tie a rate to the clock's own face.
        let reading = |w: &str| line.asks && matches!(w, "shown" | "displayed" | "indicated");
        let unsound = found
            .rest(line)
            .any(|w| UNSOUND.contains(&w) && !reading(w));
        if !found.safe(line, &[]) || unsound {
            return None;
        }
        let shape = found.shape.as_str();
        // Nothing may follow the question.
        if self.asked.is_some() {
            return None;
        }
        let part = |m: regex::Match| found.items.get(m.start()..m.end());
        if line.asks {
            let when = re!(r"[CP]rt[mpe]?|Tt[mpe]?").find(shape)?;
            let rest = format!("{}{}", shape.get(..when.start())?, shape.get(when.end()..)?);
            let wh = line.has_any(&["what", "which"]);
            if !wh || !re!(r"^(?:[CP]r?|T)$").is_match(&rest) || !grounded(lines, line, &found, &[])
            {
                return None;
            }
            let at = self.instant(part(when)?)?;
            let target = found
                .items
                .iter()
                .enumerate()
                .find(|(i, _)| *i < when.start() || *i >= when.end())?
                .1;
            self.asked = Some(match target.kind {
                'T' => at,
                _ => self.reads(self.dial(target)?, at)?,
            });
            return Some(());
        }
        if let Some(c) =
            re!(r"^(@#?[CP]*[Ss]|#?[CP]*[Ss]@)((?:[CP]?[+-]*d[+-]*u)*)$").captures(shape)
        {
            // "... is set right at 06:00 and then loses 5 minutes an hour".
            let cut = c.get(1)?.end();
            self.set(found.items.get(..cut)?)?;
            let rest = found.items.get(cut..)?;
            return if rest.is_empty() {
                Some(())
            } else {
                self.rates(rest)
            };
        }
        if re!(r"^(?:@#?[CP]*rT|#?[CP]*rT@)$").is_match(shape) {
            // "At 09:00 both clocks show the right time" sets them too.
            return self.set(&found.items);
        }
        if re!(r"^(?:[CP][+-]*d[+-]*u)+$").is_match(shape) {
            return self.rates(&found.items);
        }
        let reset = re!(r"^(?P<when>[CP]rt[mpe]?|Tt[mpe]?)(?P<who>C+)S(?P<on>P?[+-](?:du)?)?$")
            .captures(shape)
            .or_else(|| {
                re!(r"^(?P<who>C+)S(?P<when>[CP]rt[mpe]?|Tt[mpe]?)(?P<on>P?[+-](?:du)?)?$")
                    .captures(shape)
            });
        if let Some(c) = reset {
            if self.dials.iter().any(|d| d.pace.is_none()) {
                return None;
            }
            let at = self.instant(part(c.name("when")?)?)?;
            let mut who: Vec<usize> = part(c.name("who")?)?
                .iter()
                .filter_map(Item::index)
                .collect();
            who.dedup();
            let [who] = who.as_slice() else {
                return None;
            };
            let dial = self.dials.get_mut(*who)?;
            (dial.shown, dial.set) = (at, at);
            let gains = dial.gains;
            self.now = Some(at);
            self.reset = Some(*who);
            let pace = dial.pace?;
            if let Some(on) = c.name("on") {
                // "... and it carries on losing 3 minutes per hour": the same
                // way, and the same rate when one is said again.
                let said = part(on)?;
                let way = said.iter().find(|m| "+-".contains(m.kind))?.kind == '+';
                (way == gains).then_some(())?;
                let amount = said.iter().find(|m| m.kind == 'd').and_then(Item::q);
                let over = said.iter().find(|m| m.kind == 'u').and_then(Item::q);
                if let (Some(amount), Some(over)) = (amount, over) {
                    let drift = amount.over(over)?;
                    let again = if gains {
                        Q::ONE.plus(drift)?
                    } else {
                        Q::ONE.minus(drift)?
                    };
                    (again == pace).then_some(())?;
                }
            }
            return Some(());
        }
        if re!(r"^[CP]?[+-]$").is_match(shape) {
            // "It goes on losing time at the same rate": nothing changes, but
            // it must be said of the clock that was put right, the right way.
            let who = self.reset?;
            let same = found
                .get(0)
                .is_some_and(|m| m.kind != 'C' || m.index() == Some(who));
            let way = found.items.last()?.kind == '+';
            return (same && self.dials.get(who)?.gains == way).then_some(());
        }
        if index == 0 && re!(r"^#?C+$").is_match(shape) {
            // An opening sentence may simply introduce the clocks.
            if shape.starts_with('#') {
                self.headcount = found.get(0)?.n();
            }
            return Some(());
        }
        let idle = shape.bytes().all(|b| b"+-ru".contains(&b));
        (idle && (index == 0 || line.has_any(ASSUMED))).then_some(())
    }
}

/// What a drifting clock shows, or the true time, at a stated instant.
pub(super) fn drifting(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    let ticking = lines
        .iter()
        .any(|l| l.has_any(&["gains", "loses", "gaining", "losing", "fast", "slow"]));
    if problem.form != Form::Clock || !ticking {
        return None;
    }
    let dials = dials(lines);
    if !(1..=6).contains(&dials.len()) {
        return None;
    }
    let mut wall = Wall {
        dials,
        now: None,
        reset: None,
        asked: None,
        headcount: None,
    };
    for (index, line) in lines.iter().enumerate() {
        wall.line(lines, line, index)?;
    }
    let count = i128::try_from(wall.dials.len()).ok()?;
    if wall.headcount.is_some_and(|k| k != count) || wall.dials.iter().any(|d| d.pace.is_none()) {
        return None;
    }
    hhmm(wall.asked?.whole()?)
}
