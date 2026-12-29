//! Shared-work questions: people with their own paces who start, stop and
//! resume at clock times until one job is done.

use super::common::{hhmm, Form, Q};
use super::rates::{finish, Event};
use super::read::{akin, grounded, scan, timed, Found, Item, Line, Problem, Val, EVERYDAY};
use super::shifts::{ASSUMED, MOVES, SOLO};
use super::words::HAPPENINGS;

/// Who a clause speaks of.
#[derive(Clone, Debug)]
enum Who {
    Set(Vec<usize>),
    /// Whoever can do what the clause says, perhaps a stated number of them.
    Open(Option<usize>),
}

struct Move {
    at: i128,
    who: Who,
    on: bool,
    gone: bool,
}

struct Crew {
    names: Vec<String>,
    moves: Vec<Move>,
    /// How many people, or exactly who, a closing "work until done" speaks of.
    expect: Vec<Who>,
    asked: bool,
    headcount: Option<i128>,
    /// People said to work without a break.
    nonstop: Vec<usize>,
}

impl Crew {
    fn name(&self, line: &Line, at: usize) -> Found {
        let text = line.text(at);
        let text = text.strip_suffix("'s").unwrap_or(text);
        let index = self.names.iter().position(|n| n == text)?;
        line.toks.get(at).filter(|t| t.cap)?;
        Some(('N', 1, Val::N(i128::try_from(index).ok()?)))
    }

    /// "all three", "everyone" (`A`); "both", "they", "each of them" (`B`).
    fn group(&self, line: &Line, at: usize) -> Found {
        let words: Vec<&str> = (0..4).map(|k| line.text(at + k)).collect();
        let number = |k: usize| {
            line.toks.get(at + k).and_then(|t| match &t.kind {
                super::read::Kind::Num(n) => n.whole(),
                _ => None,
            })
        };
        let (kind, len, size) = match words.as_slice() {
            ["all", "of", "them", ..] => ('A', 3, -1),
            ["they", "all", ..] => ('A', 2, -1),
            ["all", ..] | ["the", ..] if number(1).is_some() => {
                let of_them =
                    usize::from(line.text(at + 2) == "of" && line.text(at + 3) == "them") * 2;
                ('A', 2 + of_them, number(1)?)
            }
            // Whoever else is still at work.
            ["the", "other" | "remaining", ..] if number(2).is_some() => ('B', 3, number(2)?),
            ["the", "others" | "rest", ..] => ('B', 2, -1),
            ["everyone", ..] | ["everybody", ..] | ["all", ..] => ('A', 1, -1),
            ["they", "both", ..] | ["the", "pair", ..] => ('B', 2, 2),
            ["both", "of", "them", ..] => ('B', 3, 2),
            ["both", ..] => ('B', 1, 2),
            ["each", "of", "them", ..] => ('B', 3, -1),
            ["they", ..] | ["each", ..] => ('B', 1, -1),
            ["he", ..] | ["she", ..] => ('B', 1, 1),
            _ => return None,
        };
        Some((kind, len, Val::N(size)))
    }

    /// One sentence of paces: a name and a length of time per clause.
    fn paces(&mut self, line: &Line, rates: &mut [Option<Q>], solo: &mut bool) -> Option<()> {
        let found = scan(line, SOLO, |at| self.name(line, at));
        found.safe(line, &[]).then_some(())?;
        *solo |= found.shape.contains('a');
        let shape = found.shape.replace('a', "");
        let items: Vec<&Item> = found.items.iter().filter(|m| m.kind != 'a').collect();
        if !re!(r"^(?:Nd)+$").is_match(&shape) && !re!(r"^(?:dN)+$").is_match(&shape) {
            return None;
        }
        for pair in items.chunks(2) {
            let (name, time) = match pair {
                [a, b] if a.kind == 'N' => (a, b),
                [a, b] => (b, a),
                _ => return None,
            };
            let minutes = time.q().filter(|m| m.positive())?;
            let slot = rates.get_mut(name.index()?)?;
            if slot.is_some() {
                return None;
            }
            *slot = Some(Q::ONE.over(minutes)?);
        }
        Some(())
    }

    /// One sentence about starting, stopping or the finished job.
    fn line(&mut self, lines: &[Line], line: &Line, index: usize) -> Option<()> {
        let found = scan(line, MOVES, |at| {
            let word = line.text(at);
            // "painted" asks about the job that the people "paint".
            let job = |l: &Line| l.toks.iter().any(|t| t.word() && akin(&t.text, word));
            // In a statement it must close "until the shed is assembled".
            let closes =
                matches!(line.before(at), "is" | "are" | "been" | "gets") && line.has("until");
            let done = word.ends_with("ed") && word.len() > 4 && (line.asks || closes);
            if done && lines.iter().filter(|l| !std::ptr::eq(*l, line)).any(job) {
                return Some(('f', 1, Val::None));
            }
            self.name(line, at)
                .or_else(|| timed(line, at))
                .or_else(|| self.group(line, at))
        });
        let shape = found.shape.as_str();
        // "When several of them work together, their rates add."
        let aside = !shape.bytes().any(|b| b"N#odt@<>&10gf".contains(&b))
            && line.has_any(ASSUMED)
            && !line.asks;
        let vouched: &[&str] = if aside {
            &["several", "more", "some"]
        } else {
            &[]
        };
        found.safe(line, vouched).then_some(())?;
        // Where someone comes or goes at a time, every word must be understood.
        let event = shape.bytes().any(|b| b"@<>&".contains(&b));
        if event && !grounded(lines, line, &found, HAPPENINGS) {
            return None;
        }
        if line.asks {
            let wh = line.has("when") || (line.has("what") && line.has_any(&["time", "moment"]));
            let fits = re!(r"^[AB]?f$").is_match(shape) && wh && !self.asked;
            self.asked = true;
            return (fits && grounded(lines, line, &found, &[])).then_some(());
        }
        if index == 0 && re!(r"^#?N+$").is_match(shape) {
            // An opening sentence may simply name the people.
            if shape.starts_with('#') {
                self.headcount = found.get(0)?.n();
            }
            return Some(());
        }
        if shape == "#" {
            self.headcount = found.get(0)?.n();
            return Some(());
        }
        if !shape.bytes().any(|b| b"N#odt@<>&".contains(&b)) && !shape.ends_with("uf") {
            return (index == 0 || line.has_any(ASSUMED)).then_some(());
        }
        // Clause by clause; `S` stands for the people a clause names.
        let clauses = [
            (re!(r"^@(N+B?|A|B)1"), 0),
            (re!(r"^@(N+B?|A|B)0+(g?)"), 1),
            (re!(r"^(N+B?|A|B)1@"), 2),
            (re!(r"^(N+B?|A|B)0+(g?)@(g?)0*"), 3),
            (re!(r"^(N+B?|A|B)c>(N+)0+(g?)"), 9),
            (re!(r"^(N+B?|A|B)c>(?:(B?)0+)?"), 4),
            (re!(r"^(N+B?|A|B)0+<[>&]"), 5),
            (re!(r"^<[>&](N+B?|A|B)0+"), 6),
            (re!(r"^(N+B?|A|B)c?uf"), 7),
            (re!(r"^(N+B?|A|B)c?z"), 11),
            (re!(r"^(N+B?|A|B)@"), 8),
            (re!(r"^(N+B?|A|B)c"), 12),
            (re!(r"^()[10]@"), 10),
        ];
        let mut at = 0;
        let mut last: Option<Vec<usize>> = None;
        let mut verb = None;
        while at < shape.len() {
            let rest = shape.get(at..)?;
            let (c, form) = clauses
                .iter()
                .find_map(|(r, f)| Some((r.captures(rest)?, *f)))?;
            if form == 10 {
                // "... and resumes at 15:00": the people just named.
                let on = found.get(at)?.kind == '1';
                let who = Who::Set(last.clone()?);
                let at_time = found.get(at + 1)?.n()?;
                self.moves.push(Move {
                    at: at_time,
                    who,
                    on,
                    gone: false,
                });
                verb = Some(on);
                at += 2;
                continue;
            }
            let subject = c.get(1)?;
            let named = found.items.get(at + subject.start()..at + subject.end())?;
            let head = named.first()?;
            let who = match head.kind {
                'N' => {
                    let people = named.iter().filter(|m| m.kind == 'N');
                    let set: Vec<usize> = people.filter_map(|m| m.index()).collect();
                    // "Ada and Bo both": the count must fit the names.
                    let count = named.iter().find(|m| m.kind == 'B').and_then(|m| m.n());
                    count
                        .is_none_or(|k| k < 0 || usize::try_from(k).ok() == Some(set.len()))
                        .then_some(())?;
                    let mut unique = set.clone();
                    unique.sort_unstable();
                    unique.dedup();
                    (unique.len() == set.len()).then_some(())?;
                    last = Some(set.clone());
                    Who::Set(set)
                }
                'A' => {
                    let size = i128::try_from(self.names.len()).ok()?;
                    (head.n()? < 0 || head.n()? == size).then_some(())?;
                    Who::Set((0..self.names.len()).collect())
                }
                _ => {
                    let size = usize::try_from(head.n()?).ok();
                    match &last {
                        // "They" is never one person.
                        Some(set)
                            if form != 7 && !(set.len() == 1 && line.text(head.at) == "they") =>
                        {
                            size.is_none_or(|k| k == set.len()).then_some(())?;
                            Who::Set(set.clone())
                        }
                        _ => Who::Open(size),
                    }
                }
            };
            let time = |kind: &[u8], nth: usize| {
                let end = at + c.get(0).map_or(0, |m| m.end());
                let mut hits = found
                    .items
                    .get(at..end)?
                    .iter()
                    .filter(|m| kind.contains(&(m.kind as u8)));
                hits.nth(nth)?.n()
            };
            let gone = matches!(form, 1 | 3)
                && (2..=3).any(|g| c.get(g).is_some_and(|m| !m.as_str().is_empty()));
            let mut push = |at: i128, on: bool, gone: bool| {
                self.moves.push(Move {
                    at,
                    who: who.clone(),
                    on,
                    gone,
                });
            };
            match form {
                0 | 2 => {
                    push(time(b"@", 0)?, true, false);
                    verb = Some(true);
                }
                1 | 3 => {
                    push(time(b"@", 0)?, false, gone);
                    verb = Some(false);
                }
                4 => {
                    // "..., when both stop": the same people, said again.
                    if let (Who::Set(set), Some(again)) =
                        (&who, c.get(2).filter(|m| !m.as_str().is_empty()))
                    {
                        let size = found.get(at + again.start())?.n()?;
                        (size < 0 || usize::try_from(size).ok() == Some(set.len())).then_some(())?;
                    }
                    push(time(b">", 0)?, false, false);
                }
                5 | 6 => {
                    let (from, to) = (time(b"<", 0)?, time(b">&", 0)?);
                    (from < to).then_some(())?;
                    push(from, false, false);
                    push(to, true, false);
                }
                7 => self.expect.push(who.clone()),
                // "... while Lou keeps working" changes nothing.
                12 => {}
                11 => match &who {
                    Who::Set(set) => self.nonstop.extend(set.iter().copied()),
                    Who::Open(_) => return None,
                },
                9 => {
                    // "... until 12:30, when Wyn stops": only the one named stops.
                    let stops = c.get(2)?;
                    let named = found.items.get(at + stops.start()..at + stops.end())?;
                    let set: Vec<usize> = named.iter().filter_map(|m| m.index()).collect();
                    if let Who::Set(all) = &who {
                        set.iter().all(|i| all.contains(i)).then_some(())?;
                    }
                    let gone = c.get(3).is_some_and(|m| !m.as_str().is_empty());
                    let at = time(b">", 0)?;
                    self.moves.push(Move {
                        at,
                        who: Who::Set(set),
                        on: false,
                        gone,
                    });
                }
                _ => push(time(b"@", 0)?, verb?, false),
            }
            at += c.get(0)?.end();
        }
        Some(())
    }
}

/// The people of the problem: capitalised words that are given a pace.
fn people(lines: &[Line]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in lines.iter().filter(|l| l.spans() > 0 && l.clocks() == 0) {
        for (i, tok) in line.toks.iter().enumerate() {
            let text = tok.text.as_str();
            // A name that opens a sentence is told apart by what follows it.
            let acts = matches!(
                line.text(i + 1),
                "could" | "can" | "would" | "takes" | "needs" | "alone" | "and" | "working"
            );
            let known = lines
                .iter()
                .any(|l| l.toks.iter().any(|t| t.proper() && t.text == text));
            let named = tok.word()
                && tok.cap
                && text.len() > 1
                && !EVERYDAY.contains(&text)
                && (tok.proper() || known || (acts && !text.ends_with("ing")));
            if named && !names.iter().any(|n| n == text) {
                names.push(text.to_string());
            }
        }
    }
    names
}

/// When a job shared by people who come and go is finished.
pub(super) fn crew(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    if problem.form != Form::Clock || !lines.iter().any(|l| l.spans() > 0) {
        return None;
    }
    let names = people(lines);
    let n = names.len();
    if !(1..=8).contains(&n) {
        return None;
    }
    let mut team = Crew {
        names,
        moves: Vec::new(),
        expect: Vec::new(),
        asked: false,
        headcount: None,
        nonstop: Vec::new(),
    };
    let mut rates = vec![None; n];
    let mut solo = false;
    for (index, line) in lines.iter().enumerate() {
        match (line.spans() > 0, line.clocks() > 0) {
            (true, false) => team.paces(line, &mut rates, &mut solo)?,
            (false, _) => team.line(lines, line, index)?,
            (true, true) => return None,
        }
    }
    let rates: Vec<Q> = rates.into_iter().collect::<Option<_>>()?;
    // A pace that is not said to be a solo pace cannot be added to others.
    if !solo
        || !team.asked
        || team
            .headcount
            .is_some_and(|k| usize::try_from(k).ok() != Some(n))
    {
        return None;
    }
    // Clauses such as "both resume" are settled by who is working at the time.
    team.moves.sort_by_key(|m| m.at);
    let (mut on, mut gone) = (vec![false; n], vec![false; n]);
    let mut events: Vec<Event> = Vec::new();
    let mut seen = vec![false; n];
    for (i, step) in team.moves.iter().enumerate() {
        let set = match &step.who {
            Who::Set(set) => set.clone(),
            Who::Open(size) => {
                let alone = team
                    .moves
                    .iter()
                    .enumerate()
                    .all(|(j, m)| j == i || m.at != step.at);
                let fit: Vec<usize> = (0..n)
                    .filter(|p| on.get(*p) != Some(&step.on) && gone.get(*p) == Some(&false))
                    .collect();
                if !alone || fit.is_empty() || size.is_some_and(|k| k != fit.len()) {
                    return None;
                }
                fit
            }
        };
        for p in set {
            // Nobody comes back after leaving for good.
            if *gone.get(p)? {
                return None;
            }
            *on.get_mut(p)? = step.on;
            *gone.get_mut(p)? = step.gone;
            *seen.get_mut(p)? = true;
            events.push((step.at, p, step.on));
        }
    }
    if events.iter().any(|e| !e.2 && team.nonstop.contains(&e.1)) {
        return None;
    }
    let start = events.iter().map(|e| e.0).min()?;
    if seen.contains(&false) {
        return None;
    }
    let (done, on) = finish(start, &rates, &vec![false; n], &events)?;
    let working: Vec<usize> = (0..n).filter(|i| on.get(*i) == Some(&true)).collect();
    let agrees = team.expect.iter().all(|who| match who {
        Who::Open(size) => size.is_none_or(|k| k == working.len()),
        Who::Set(set) => {
            let mut set = set.clone();
            set.sort_unstable();
            set == working
        }
    });
    if !agrees {
        return None;
    }
    hhmm(done.whole()?)
}
