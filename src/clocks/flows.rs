//! The part the second readers for filling and for shared work have in
//! common: things that switch on and off at clock times until one job is
//! done. A sentence is read clause by clause; each clause must come out as
//! a whole event, a statement about the end, or nothing at all.

use super::common::{hhmm, Q};
use super::lexicon::{BONDS, OPENERS, SAFE};
use super::plain::Page;
use super::rates::{finish, Event};
use super::read::Kind;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Part {
    /// Named things.
    Who(Vec<usize>),
    /// Whoever fits ("both", "all three"), perhaps a stated number.
    Open(Option<usize>),
    /// The ones just spoken of, or else whoever fits.
    They,
    /// Whoever fits apart from the ones just spoken of.
    Others(Option<usize>),
    /// Never to switch on again ("for good").
    Gone,
    /// Switched on or off.
    Pol(bool),
    At(i128),
    /// "At that moment": the time told last.
    Same,
    From(i128),
    To(i128),
    Till(i128),
    Neg,
    Until,
    Done,
    /// Right to the end ("throughout").
    Ever,
    Empty,
    /// "At all other times".
    Other,
    /// Carrying on as before.
    Goes,
    /// A reference that cannot be resolved.
    Vague,
    Stop,
}

#[derive(Clone, Debug)]
pub(super) enum Group {
    Set(Vec<usize>),
    Open(Option<usize>),
    /// Whoever fits outside the given set.
    Others(Vec<usize>, Option<usize>),
}

#[derive(Default, Debug)]
pub(super) struct Story {
    /// People who all begin idle, not devices with a stated first state.
    pub(super) crew: bool,
    pub(super) start: Option<i128>,
    /// The vessel is said to be empty without a time.
    pub(super) dry: bool,
    pub(super) events: Vec<(i128, Group, bool)>,
    /// States told without a time: how things stand at the start.
    pub(super) initial: Vec<(usize, bool)>,
    /// The state some things must be in when the job is done.
    pub(super) kept: Vec<(Option<Group>, bool)>,
    /// Events after which the same things never switch on again.
    pub(super) gone: Vec<usize>,
    pub(super) nonstop: Vec<usize>,
    /// Sentences that speak of the end of the job.
    pub(super) ends: Vec<usize>,
    pub(super) last_who: Option<Group>,
    /// The time the sentence before ended on, and its line.
    pub(super) carry: Option<(usize, i128)>,
}

/// The lengths of time in a sentence. "One day ..." opening a sentence is
/// story-telling, not a length.
pub(super) fn lengths(page: &Page, l: usize) -> usize {
    let Some(line) = page.lines.get(l) else {
        return 0;
    };
    let told = line.toks.first().is_some_and(|t| t.text == "one day");
    line.spans().saturating_sub(usize::from(told))
}

/// Marks the story-telling "One day" so that nobody takes it for a length,
/// and the "if" of a sentence that only gives lengths ("if left alone").
pub(super) fn someday(page: &mut Page) {
    for l in 0..page.lines.len() {
        if page.text(l, 0) == "one day" {
            page.mark(l, 0, 1);
        }
        let rating = lengths(page, l) > 0 && page.lines.get(l).is_some_and(|x| x.clocks() == 0);
        for i in 0..page.lines.get(l).map_or(0, |x| x.toks.len()) {
            if rating && page.text(l, i) == "if" {
                page.mark(l, i, 1);
            }
            // "The speeds add": a noun here, not something speeding up.
            let owned = ["the", "their", "all", "these", "those", "our", "both", "of"];
            if page.text(l, i) == "speeds" && owned.contains(&page.text(l, i.wrapping_sub(1))) {
                page.mark(l, i, 1);
            }
        }
    }
}

/// A rate that is not the one thing's own, or not for the one job: "with an
/// apprentice", "could tile two halls".
pub(super) fn assisted(page: &Page, words: &[&str]) -> bool {
    page.lines.iter().enumerate().any(|(l, line)| {
        lengths(page, l) > 0
            && (0..line.toks.len()).any(|i| {
                let known = |w: &str| SAFE.contains(&w) || words.contains(&w);
                let at = i + 1 + usize::from(matches!(line.text(i + 1), "a" | "an" | "the" | "some"));
                let aided = line.text(i) == "with" && line.toks.get(at).is_some_and(|t| t.word()) && !known(line.text(at));
                // "With the inlet off": a state, not a helper.
                let state = (at + 1..at + 4).any(|k| matches!(line.text(k), "off" | "on" | "shut" | "closed" | "open" | "opened" | "running" | "out" | "in"));
                // "With the backup pump alone": that one thing by itself.
                let own = (at + 1..at + 4).any(|k| matches!(line.text(k), "alone" | "only"));
                let aided = aided && !state && !own;
                // "9 hours for Ahmed and a trainee": a pair, not one worker.
                let paired = line.text(i) == "and"
                    && i.checked_sub(1).and_then(|k| line.toks.get(k)).is_some_and(|t| t.cap && !t.stop)
                    && matches!(line.text(i + 1), "a" | "an" | "his" | "her" | "their" | "some" | "another")
                    && line.toks.get(i + 2).is_some_and(|t| t.word());
                // "4 hours at full pressure", "12 hours on a good day".
                let after = i.checked_sub(1).and_then(|k| line.toks.get(k)).is_some_and(|t| matches!(t.kind, Kind::Span(_)) && !t.stop);
                let fair = after
                    && (line.text(i) == "at" && matches!(line.text(i + 1), "full" | "high" | "low" | "top" | "best" | "half" | "maximum" | "normal")
                        || line.text(i) == "on" && matches!(line.text(i + 1), "a" | "an" | "good" | "bad" | "most" | "some")
                        || line.text(i) == "in" && matches!(line.text(i + 1), "good" | "bad" | "dry" | "wet" | "fine" | "summer" | "winter"));
                let aided = aided || paired || fair;
                let several = matches!(line.toks.get(i).map(|t| &t.kind), Some(Kind::Num(q)) if q.whole().is_some_and(|n| n > 1));
                let lead = i.checked_sub(1).and_then(|k| line.toks.get(k)).filter(|t| t.word() && !t.stop);
                let grouped = lead.is_none_or(|t| {
                    let w = t.text.as_str();
                    BONDS.contains(&w) || OPENERS.contains(&w) || matches!(w, "is" | "are" | "has" | "have" | "me" | "any" | "or") || t.cap
                });
                let labelled = lead.is_some() && line.toks.get(i + 1).is_none_or(|t| !t.word() || known(&t.text));
                aided || (several && !grouped && !labelled)
            })
    })
}

/// "At that moment", "at the same time": how many tokens say so.
pub(super) fn same_time(page: &Page, l: usize, i: usize) -> Option<(Part, usize)> {
    let words: Vec<&str> = (0..4).map(|k| page.text(l, i + k)).collect();
    let when = |w: &str| matches!(w, "moment" | "time" | "instant" | "point" | "minute");
    match words.as_slice() {
        ["at", "that" | "this" | "which", w, ..] if when(w) => Some((Part::Same, 3)),
        ["at", "the" | "that", "same" | "very", w] if when(w) => Some((Part::Same, 4)),
        _ => None,
    }
}

/// Ways of saying that the rates stay as they are.
pub(super) const STEADY: &[&str] = &[
    "do not vary",
    "does not vary",
    "don't vary",
    "doesn't vary",
    "will not vary",
    "did not vary",
    "no further changes are made",
    "no other changes are made",
    "nothing else is touched",
    "nothing else changes",
    "nothing else is changed",
    "nothing else happens",
    "no one else is touched",
    "no one else changes",
    "no one else is changed",
    "no one else happens",
    "nobody speeds up or slows down",
    "nobody ever speeds up or slows down",
    "nobody gets faster or slower",
    "nobody gets tired",
    "no one speeds up or slows down",
    "no one ever speeds up or slows down",
    "no one gets faster or slower",
    "no one gets tired",
    "none of them speeds up or slows down",
    "none of them ever speeds up or slows down",
    "none of them gets faster or slower",
    "none of them gets tired",
    "neither of them speeds up or slows down",
    "neither of them ever speeds up or slows down",
    "neither of them gets faster or slower",
    "neither of them gets tired",
    "even pace",
    "just as it had before",
    "as it had before",
    "as it had been",
    "just as before",
    "even speed",
    "even rate",
    "never change",
    "never changes",
    "never vary",
    "never varies",
    "do not change",
    "does not change",
    "don't change",
    "doesn't change",
    "ever changes",
    "ever change",
    "ever changed",
    "never changed",
    "never varied",
    "did not change",
    "didn't change",
    "none of these rates ever changes",
    "none of these rates ever changed",
    "none of these rates ever varies",
    "none of these rates ever varied",
    "none of the rates ever changes",
    "none of the rates ever changed",
    "neither rate ever changes",
    "neither rate ever changed",
    "neither rate ever varies",
    "neither rate ever varied",
];

type Label<'a> = &'a dyn Fn(&Page, usize, usize) -> Option<(Part, usize)>;

const JOINTS: &[&str] = &[
    "and", "but", "then", "while", "when", "whereas", "so", "once",
];

impl Story {
    /// Reads one sentence that carries no length of time.
    pub(super) fn line(&mut self, page: &mut Page, l: usize, label: Label) -> Option<()> {
        let n = page.lines.get(l)?.toks.len();
        let mut items: Vec<(Part, usize, usize)> = Vec::new();
        let mut i = 0;
        while i < n {
            let tok = page.tok(l, i)?;
            let edge = i > 0 && page.tok(l, i - 1).is_some_and(|t| t.stop);
            if edge {
                items.push((Part::Stop, i, 0));
            }
            if let Kind::Clock(minutes) = tok.kind {
                let lead = page.text(l, i.wrapping_sub(1));
                let open = matches!(items.last(), Some((Part::From(_), ..)));
                let part = match lead {
                    "from" | "between" => Part::From(minutes),
                    "to" | "until" | "till" | "and" if open => Part::To(minutes),
                    "until" | "till" => Part::Till(minutes),
                    "before" | "around" | "about" | "by" => return None,
                    _ => Part::At(minutes),
                };
                let led = matches!(lead, "until" | "till" | "after" | "since");
                items.push((part, i - usize::from(led), 1 + usize::from(led)));
                i += 1;
                continue;
            }
            // "between 08:15 and 09:30": the "and" joins the two times.
            let spans = matches!(items.last(), Some((Part::From(_), ..)))
                && matches!(page.tok(l, i + 1).map(|t| &t.kind), Some(Kind::Clock(_)));
            if let Some((mut part, len)) = label(page, l, i) {
                if part == Part::Same {
                    let told = |p: &(Part, usize, usize)| {
                        matches!(
                            p.0,
                            Part::At(_) | Part::From(_) | Part::To(_) | Part::Till(_)
                        )
                    };
                    part = match self.carry {
                        // "Opened at 09:00 and, at the same time, ...".
                        _ if items.iter().any(told) => Part::Stop,
                        Some((was, at)) if was + 1 == l => Part::At(at),
                        _ => return None,
                    };
                    page.mark(l, i, len);
                }
                items.push((part, i, len));
                i += len.max(1);
                continue;
            }
            if JOINTS.contains(&tok.text.as_str()) && !spans {
                items.push((Part::Stop, i, 0));
            }
            i += 1;
        }
        for (part, at, len) in &items {
            if *part != Part::Stop {
                page.mark(l, *at, *len);
            }
        }
        // "Ingrid and Pavel stop": names joined by "and" or commas are one subject.
        let mut joined: Vec<(Part, usize, usize)> = Vec::new();
        for item in items {
            let n = joined.len();
            // "..., leaving the drain shut": another word between them parts them.
            let near = joined.get(n.wrapping_sub(2)).is_some_and(|a| {
                (a.1 + a.2..item.1).all(|k| {
                    matches!(
                        page.text(l, k),
                        "and"
                            | "the"
                            | "a"
                            | "both"
                            | "then"
                            | "one"
                            | "my"
                            | "or"
                            | "also"
                            | "plus"
                            | "too"
                    )
                })
            });
            let pair = match (joined.get(n.wrapping_sub(2)), joined.last(), &item.0) {
                (Some((Part::Who(a), ..)), Some((Part::Stop, ..)), Part::Who(b)) if near => {
                    Some(a.iter().chain(b).copied().collect::<Vec<usize>>())
                }
                _ => None,
            };
            match (pair, joined.last(), &item.0) {
                (Some(all), ..) => {
                    joined.pop();
                    if let Some(slot) = joined.last_mut() {
                        slot.0 = Part::Who(all);
                        slot.2 = item.1 + item.2 - slot.1;
                    }
                }
                (None, Some((Part::Stop, ..)), Part::Stop) => {}
                (None, Some((Part::Pol(a), ..)), Part::Pol(b)) if a == b => {}
                // "They all", "they both": the second word says how many.
                (None, Some((Part::They, ..)), Part::Open(size)) => {
                    if let Some(slot) = joined.last_mut() {
                        slot.0 = Part::Open(*size);
                    }
                }
                // "The two of them"; "Mirela and Anton both".
                (None, Some((Part::Open(_) | Part::Who(_), ..)), Part::They) => {}
                (None, Some((Part::Who(set), ..)), Part::Open(size))
                    if size.is_none_or(|k| k == set.len()) => {}
                _ => joined.push(item),
            }
        }
        // "Only the first pump is kept running": what of the others?
        let alone = |at: usize| {
            (1..=2).any(|b| at.checked_sub(b).is_some_and(|k| page.text(l, k) == "only"))
        };
        if joined
            .iter()
            .any(|p| matches!(p.0, Part::Who(_)) && alone(p.1))
        {
            return None;
        }
        let pronoun = page
            .lines
            .get(l)?
            .has_any(&["it", "he", "she", "they", "them"]);
        // "13:40: tank empty; pump 1 started": the time holds past a semicolon.
        let held = l
            .checked_sub(1)
            .filter(|p| page.open.get(*p) == Some(&true));
        let mut time: Option<i128> = self.carry.filter(|c| Some(c.0) == held).map(|c| c.1);
        // A time said in a clause of its own must be used by a later clause.
        let mut waiting = false;
        let mut spoken: Vec<Group> = Vec::new();
        let mut who: Option<Group> = self.last_who.clone().filter(|_| pronoun);
        let mut pol: Option<bool> = None;
        // A group that stops "until 12:00, when both stop": said twice.
        let mut echo: Option<i128> = None;
        let timed = joined
            .iter()
            .any(|p| matches!(p.0, Part::At(_) | Part::From(_) | Part::Till(_)));
        let mut edges: Vec<usize> = joined
            .iter()
            .filter(|p| p.0 == Part::Stop)
            .map(|p| p.1)
            .collect();
        edges.push(n);
        let mut from = 0;
        for (clause, to) in joined.split(|p| p.0 == Part::Stop).zip(edges) {
            let span = (from, to);
            from = to;
            if clause.is_empty() {
                continue;
            }
            let has = |want: &Part| clause.iter().any(|p| &p.0 == want);
            // An unclear mention is harmless only where nothing happens.
            let acting = clause
                .iter()
                .any(|p| matches!(p.0, Part::Pol(_) | Part::Until | Part::Neg | Part::Other));
            if has(&Part::Vague) && (timed || acting) {
                return None;
            }
            let mut subjects: Vec<Group> = Vec::new();
            for part in clause {
                // "The others" are told apart from whoever was last spoken of.
                let apart = matches!(part.0, Part::Others(_));
                let near = if apart {
                    who.as_ref().or(self.last_who.as_ref())
                } else {
                    who.as_ref()
                };
                match (&part.0, near) {
                    (Part::Who(set), _) => subjects.push(Group::Set(set.clone())),
                    (Part::Open(size), _) => subjects.push(Group::Open(*size)),
                    (Part::They, Some(Group::Set(set))) if set.len() > 1 => {
                        subjects.push(Group::Set(set.clone()));
                    }
                    (Part::They, _) => subjects.push(Group::Open(None)),
                    (Part::Others(size), Some(Group::Set(set))) => {
                        subjects.push(Group::Others(set.clone(), *size));
                    }
                    (Part::Others(_), _) => return None,
                    _ => {}
                }
            }
            spoken.extend(subjects.iter().cloned());
            // "The chute, closed at first, is opened ...": the subject holds on.
            if let [one] = subjects.as_slice() {
                who = Some(one.clone());
            }
            let pols: Vec<bool> = clause
                .iter()
                .filter_map(|p| match p.0 {
                    Part::Pol(on) => Some(on),
                    _ => None,
                })
                .collect();
            let times: Vec<&Part> = clause
                .iter()
                .map(|p| &p.0)
                .filter(|p| matches!(p, Part::At(_) | Part::From(_) | Part::To(_) | Part::Till(_)))
                .collect();
            let neg = has(&Part::Neg);
            if (has(&Part::Until) && has(&Part::Done)) || has(&Part::Ever) {
                // "... stay on until the tank is full".
                self.ends.push(l);
                let at = |want: &Part| clause.iter().position(|p| &p.0 == want);
                if let (Some(a), Some(b)) = (at(&Part::Until), at(&Part::Done)) {
                    // "Until the last board is painted": the words between name the job.
                    let (lo, hi) = (clause.get(a)?.1 + 1, clause.get(b)?.1);
                    if a + 1 == b && lo < hi && hi - lo <= 5 {
                        page.mark(l, lo, hi - lo);
                    }
                }
                let state = match (pols.as_slice(), neg) {
                    ([], _) | ([true], false) => true,
                    ([false], true) => true,
                    ([false], false) => false,
                    _ => return None,
                };
                if !times.is_empty() {
                    return None;
                }
                match subjects.as_slice() {
                    [] if pols.is_empty() => {}
                    [] => self.kept.push((who.clone(), state)),
                    [one] => self.kept.push((Some(one.clone()), state)),
                    _ => return None,
                }
                continue;
            }
            if has(&Part::Until) || (has(&Part::Done) && !page.lines.get(l)?.asks && timed) {
                return None;
            }
            if neg {
                // "does not come back", "takes no break".
                let ([on], true) = (pols.as_slice(), times.is_empty()) else {
                    return None;
                };
                let group = match subjects.as_slice() {
                    [] => who.clone()?,
                    [one] => one.clone(),
                    _ => return None,
                };
                if *on {
                    // Whoever the event just told of is concerned.
                    let last = self.events.len().checked_sub(1)?;
                    let same = match (subjects.as_slice(), self.events.get(last).map(|e| &e.1)) {
                        ([], _) => true,
                        ([Group::Set(a)], Some(Group::Set(b))) => {
                            a.len() == b.len() && a.iter().all(|x| b.contains(x))
                        }
                        _ => false,
                    };
                    same.then_some(())?;
                    self.gone.push(last);
                } else {
                    let Group::Set(set) = group else {
                        return None;
                    };
                    self.nonstop.extend(set);
                }
                continue;
            }
            if has(&Part::Empty) {
                match times.as_slice() {
                    [] if time.is_some() => {
                        self.begin(time?)?;
                        waiting = false;
                    }
                    [] => self.dry = true,
                    [Part::At(at)] => self.begin(*at)?,
                    _ => return None,
                }
            }
            if has(&Part::Other) {
                // "... and closed at all other times": how it stands at the start.
                let ([state], Some(Group::Set(set))) =
                    (pols.as_slice(), subjects.first().cloned().or(who.clone()))
                else {
                    return None;
                };
                self.initial.extend(set.iter().map(|d| (*d, *state)));
                continue;
            }
            // Who does what: one verb for everything named, or pairs in order.
            let glue = |k: usize| {
                let lone = [
                    "and", "but", "then", "at", "only", "again", "is", "was", "does", "did",
                    "while", "from", "by",
                ];
                page.marked(l, k) || lone.contains(&page.text(l, k))
            };
            let mut acts: Vec<(Group, bool)> = Vec::new();
            match (subjects.as_slice(), pols.as_slice()) {
                ([], []) => {}
                (_, [one]) if !subjects.is_empty() => {
                    acts.extend(subjects.iter().map(|g| (g.clone(), *one)));
                }
                ([], [one]) => acts.push((who.clone()?, *one)),
                ([one], []) => {
                    // "..., Bram at 10:25": the verb of the clause before.
                    let bare = clause
                        .iter()
                        .all(|p| !matches!(p.0, Part::Goes | Part::Done | Part::Empty));
                    if !times.is_empty() && bare && (span.0..span.1).all(glue) {
                        acts.push((one.clone(), pol?));
                    } else if has(&Part::Goes) && matches!(times.as_slice(), [Part::Till(_)]) {
                        acts.push((one.clone(), true));
                    } else if clause.len() == 1 {
                        // "The chute, closed at first, ...": the subject waits for its verb.
                    } else if !times.is_empty() || (timed && !has(&Part::Goes) && !has(&Part::Done))
                    {
                        return None;
                    }
                }
                (many, each) if many.len() == each.len() => {
                    acts.extend(many.iter().cloned().zip(each.iter().copied()));
                }
                _ => return None,
            }
            let at = match times.as_slice() {
                [] => time,
                // "Back at it from 10:00": a state that begins then.
                [Part::At(at)] | [Part::From(at)] => Some(*at),
                [Part::Till(at)] => {
                    // "... is open until 10:00": on before, off from then.
                    for (group, state) in &acts {
                        let Group::Set(set) = group else {
                            return None;
                        };
                        let heard = |d: &usize| {
                            self.initial.iter().any(|s| s.0 == *d)
                                || self
                                    .events
                                    .iter()
                                    .any(|e| matches!(&e.1, Group::Set(s) if s.contains(d)))
                        };
                        if !self.crew {
                            let fresh: Vec<usize> =
                                set.iter().copied().filter(|d| !heard(d)).collect();
                            self.initial.extend(fresh.iter().map(|d| (*d, *state)));
                        }
                        self.events.push((*at, group.clone(), !state));
                    }
                    (!acts.is_empty()).then_some(())?;
                    echo = Some(*at);
                    time = Some(*at);
                    who = acts.last().map(|a| a.0.clone());
                    pol = acts.last().map(|a| !a.1);
                    continue;
                }
                [Part::From(a), Part::To(b)] => {
                    (a < b && !acts.is_empty()).then_some(())?;
                    for (group, state) in &acts {
                        self.events.push((*a, group.clone(), *state));
                        self.events.push((*b, group.clone(), !state));
                    }
                    who = acts.last().map(|a| a.0.clone());
                    pol = None;
                    time = None;
                    continue;
                }
                _ => return None,
            };
            if has(&Part::Gone) && acts.is_empty() && times.is_empty() && subjects.is_empty() {
                // "... and takes no further part": said of the event just told.
                self.gone.push(
                    self.events
                        .len()
                        .checked_sub(1)
                        .filter(|_| time.is_some())?,
                );
                continue;
            }
            if has(&Part::Gone) && (acts.is_empty() || acts.iter().any(|a| a.1) || at.is_none()) {
                return None;
            }
            if let (Some(until), [(group, false)], true) = (echo, acts.as_slice(), times.is_empty())
            {
                // The same stop, said again: "..., when both stop for lunch".
                let before = self.events.iter().rev().find(|e| e.0 == until && !e.2)?;
                let same = match (group, &before.1) {
                    (Group::Open(None), _) => true,
                    (Group::Open(Some(k)), Group::Set(s)) => *k == s.len(),
                    (Group::Set(a), Group::Set(b)) => a.iter().all(|x| b.contains(x)),
                    _ => false,
                };
                same.then_some(())?;
                continue;
            }
            for (group, state) in &acts {
                match (at, group) {
                    (Some(at), _) => {
                        if has(&Part::Gone) {
                            self.gone.push(self.events.len());
                        }
                        self.events.push((at, group.clone(), *state));
                    }
                    // "Pipes A and B are left open": told of the end, not the start.
                    (None, Group::Set(_))
                        if has(&Part::Goes) && !self.crew && !self.events.is_empty() =>
                    {
                        self.kept.push((Some(group.clone()), *state));
                    }
                    (None, Group::Set(set)) => {
                        self.initial.extend(set.iter().map(|d| (*d, *state)))
                    }
                    (None, _) => return None,
                }
            }
            if !times.is_empty() {
                time = at;
                waiting = acts.is_empty() && !has(&Part::Empty);
            } else if !acts.is_empty() {
                waiting = false;
            }
            if let Some(last) = acts.last() {
                (who, pol) = (Some(last.0.clone()), Some(last.1));
            }
        }
        if waiting {
            return None;
        }
        self.carry = time.map(|t| (l, t));
        // "It" in the next sentence: the one thing this sentence spoke of.
        let one = match spoken.as_slice() {
            [first, rest @ ..] => match first {
                Group::Set(a) if rest.iter().all(|g| matches!(g, Group::Set(b) if a == b)) => {
                    Some(first.clone())
                }
                _ => None,
            },
            [] => who.filter(|_| pronoun),
        };
        self.last_who = one;
        Some(())
    }

    fn begin(&mut self, at: i128) -> Option<()> {
        (self.start.replace(at).is_none_or(|was| was == at)).then_some(())
    }

    /// Plays the story and gives the minute the job is done. `crew` things
    /// all begin switched off and the story starts with its first event.
    pub(super) fn play(&self, rates: &[Q]) -> Option<String> {
        let (n, crew) = (rates.len(), self.crew);
        let mut order: Vec<usize> = (0..self.events.len()).collect();
        order.sort_by_key(|i| self.events.get(*i).map(|e| e.0));
        let first = self.events.iter().map(|e| e.0).min()?;
        let start = match (crew, self.start, self.dry) {
            (true, ..) | (false, None, true) => first,
            (false, Some(at), _) => at,
            _ => return None,
        };
        if first < start {
            return None;
        }
        // How each thing stands at the start.
        let mut on: Vec<Option<bool>> = vec![crew.then_some(false); n];
        for (thing, state) in &self.initial {
            let slot = on.get_mut(*thing)?;
            if slot.replace(*state).is_some_and(|was| was != *state) || crew {
                return None;
            }
        }
        let mut gone = vec![false; n];
        let mut events: Vec<Event> = Vec::new();
        for i in order {
            let (at, group, state) = self.events.get(i)?;
            let alone = self.events.iter().filter(|e| e.0 == *at).count() == 1;
            let set = match group {
                Group::Set(set) => set.clone(),
                Group::Open(_) | Group::Others(..) => {
                    let (out, size): (&[usize], _) = match group {
                        Group::Others(out, size) => (out, size),
                        Group::Open(size) => (&[], size),
                        Group::Set(_) => return None,
                    };
                    let fit: Vec<usize> = (0..n)
                        .filter(|p| {
                            on.get(*p) == Some(&Some(!state)) && gone.get(*p) == Some(&false)
                        })
                        .filter(|p| !out.contains(p))
                        .collect();
                    if !alone || fit.is_empty() || size.is_some_and(|k| k != fit.len()) {
                        return None;
                    }
                    fit
                }
            };
            for p in set {
                if *gone.get(p)? && *state {
                    return None;
                }
                let slot = on.get_mut(p)?;
                let known = *slot;
                *slot = Some(*state);
                if self.gone.contains(&i) {
                    *gone.get_mut(p)? = true;
                }
                if *at == start && !crew {
                    // Told at the very start: how the thing stands then.
                    continue;
                }
                match known {
                    // The same thing said twice is said once.
                    Some(was) if was == *state => {
                        events.contains(&(*at, p, *state)).then_some(())?;
                    }
                    Some(_) => events.push((*at, p, *state)),
                    // First heard of when switched on: it was off until then.
                    None if *state => events.push((*at, p, true)),
                    None => return None,
                }
            }
        }
        // The state at the start: told then, told without a time, or off.
        let mut initial = Vec::new();
        for p in 0..n {
            let told = self.events.iter().find_map(|e| match &e.1 {
                Group::Set(set) if e.0 == start && set.contains(&p) && !crew => Some(e.2),
                _ => None,
            });
            let stated = self.initial.iter().find(|s| s.0 == p).map(|s| s.1);
            let later = events
                .iter()
                .filter(|e| e.1 == p)
                .min_by_key(|e| e.0)
                .map(|e| e.2);
            if let (Some(a), Some(b)) = (told, stated) {
                (a == b).then_some(())?;
            }
            let state = told.or(stated).or(later.filter(|on| *on).map(|_| false))?;
            if later == Some(state) {
                return None;
            }
            initial.push(state);
        }
        if events.iter().any(|e| !e.2 && self.nonstop.contains(&e.1)) {
            return None;
        }
        let (done, running) = finish(start, rates, &initial, &events)?;
        for (group, state) in &self.kept {
            let fits = match group {
                Some(Group::Set(set)) => set.iter().all(|p| running.get(*p) == Some(state)),
                Some(Group::Open(size)) => {
                    let count = running.iter().filter(|r| *r == state).count();
                    size.is_none_or(|k| k == count) && count > 0
                }
                Some(Group::Others(out, size)) => {
                    let rest = running
                        .iter()
                        .enumerate()
                        .filter(|(p, r)| *r == state && !out.contains(p));
                    let count = rest.count();
                    size.is_none_or(|k| k == count) && count > 0
                }
                None => true,
            };
            fits.then_some(())?;
        }
        hhmm(done.whole()?)
    }
}
