//! Shared-work questions: people with their own paces who start, stop and
//! resume at clock times until one job is done.

use super::common::{clauses, clock, count, form, hhmm, plain, span, Form, Q};
use super::rates::{finish, Event};

#[derive(Default)]
struct Crew {
    names: Vec<String>,
    rates: Vec<Q>,
    verb: Option<String>,
    object: Option<String>,
}

impl Crew {
    /// Whether a word names the job itself: "tiling", "hall", "work".
    fn job_word(&self, word: &str) -> bool {
        if matches!(word, "work" | "working" | "job" | "task") {
            return true;
        }
        let (Some(verb), Some(object)) = (&self.verb, &self.object) else {
            return false;
        };
        let stem = verb.strip_suffix('e').unwrap_or(verb);
        let doubled = verb.chars().last().map(|c| format!("{verb}{c}ing"));
        word == format!("{verb}ing")
            || word == format!("{stem}ing")
            || doubled.as_deref() == Some(word)
            || object.split(' ').any(|w| w == word)
    }

    /// Whether a word says the job is over: "finished", or "tiled" for "tile".
    fn done_word(&self, word: &str) -> bool {
        if matches!(word, "finished" | "done" | "complete" | "completed") {
            return true;
        }
        let Some(verb) = &self.verb else {
            return false;
        };
        let doubled = verb.chars().last().map(|c| format!("{verb}{c}ed"));
        word == format!("{verb}ed")
            || word == format!("{verb}d")
            || doubled.as_deref() == Some(word)
    }

    fn padded(&self, middle: Option<&str>, extra: &[&str]) -> bool {
        middle
            .unwrap_or("")
            .split(' ')
            .filter(|w| !w.is_empty())
            .all(|w| extra.contains(&w) || self.job_word(w))
    }

    /// Reads "working alone, Ana could tile a hall in 12 hours, Ben in 15 hours".
    fn paces(&mut self, s: &str) -> Option<()> {
        let (body, mut solo) = match re!(
            r"^(?:(?:each )?working (?:alone|single-handed|on (?:his|her|their) own|by (?:himself|herself|themselves))|on (?:his|her|their) own)(?: at (?:a|his|her|their|their own) (?:steady|constant|fixed|even) (?:pace|rate|speed))?, (.+)$"
        )
        .captures(s)
        {
            Some(c) => (c.get(1)?.as_str(), true),
            None => (s, false),
        };
        let mut any = false;
        for clause in clauses(body) {
            let (name, time) = if let Some(c) = re!(
                r"^([a-z]+)( alone| working alone| on (?:his|her|their) own)? (?:could|can|would) ([a-z]+) (?:(?:an?|the) ([a-z]+(?: [a-z]+)?)|it)( single-handed| unaided| on (?:his|her|their) own)? in (.+)$"
            )
            .captures(clause)
            {
                let verb = c.get(3)?.as_str();
                solo |= c.get(2).is_some() || c.get(5).is_some();
                match c.get(4).map(|m| m.as_str()) {
                    Some(object) => {
                        let object = match object.strip_suffix(" alone") {
                            Some(cut) => {
                                solo = true;
                                cut
                            }
                            None => object,
                        };
                        if !plain(object, 2) || !plain(verb, 1) {
                            return None;
                        }
                        match (&self.verb, &self.object) {
                            (Some(v), Some(o)) if v != verb || o != object => return None,
                            _ => {}
                        }
                        self.verb = Some(verb.to_string());
                        self.object = Some(object.to_string());
                    }
                    None => {
                        if self.verb.as_deref().is_none_or(|v| v != verb && verb != "do") {
                            return None;
                        }
                    }
                }
                (c.get(1)?.as_str(), c.get(6)?.as_str())
            } else if let Some(c) =
                re!(r"^([a-z]+)( alone)? (?:would|could) (?:take|need) (.+)$").captures(clause)
            {
                self.verb.as_ref()?;
                solo |= c.get(2).is_some();
                (c.get(1)?.as_str(), c.get(3)?.as_str())
            } else {
                let c = re!(r"^([a-z]+)( alone)? in (.+)$").captures(clause)?;
                any.then_some(())?;
                solo |= c.get(2).is_some();
                (c.get(1)?.as_str(), c.get(3)?.as_str())
            };
            any = true;
            let minutes = span(time)?;
            if !plain(name, 1) || !minutes.positive() || self.names.iter().any(|n| n == name) {
                return None;
            }
            self.names.push(name.to_string());
            self.rates.push(Q::ONE.over(minutes)?);
        }
        // A pace that is not said to be a solo pace cannot be added to others.
        solo.then_some(())
    }

    fn party(&self, s: &str) -> Option<Vec<usize>> {
        let size = self.names.len();
        let all: Vec<usize> = (0..size).collect();
        match s {
            "everyone" | "everybody" | "all of them" | "they all" | "they" => return Some(all),
            "both" | "both of them" | "the two" | "the two of them" => {
                return (size == 2).then_some(all)
            }
            _ => {}
        }
        if let Some(n) = s.strip_prefix("all ").or_else(|| s.strip_prefix("the ")) {
            let n = n.strip_suffix(" of them").unwrap_or(n);
            return (count(n) == i128::try_from(size).ok() && size >= 2).then_some(all);
        }
        let mut out = Vec::new();
        for part in clauses(s) {
            let i = self.names.iter().position(|n| n == part)?;
            if out.contains(&i) {
                return None;
            }
            out.push(i);
        }
        Some(out)
    }
}

/// How many people a closing "from then on ... work" clause speaks of.
enum Expect {
    Any,
    Count(usize),
    Set(Vec<usize>),
}

/// Cuts a sentence after each clock time that is followed by a list joiner.
fn timed_clauses(s: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0;
    for c in re!(r"\d:\d\d(, and |, | and )").captures_iter(s) {
        let joiner = c.get(1)?;
        out.push(s.get(start..joiner.start())?);
        start = joiner.end();
    }
    out.push(s.get(start..)?);
    Some(out)
}

/// When a job shared by people who come and go is finished.
pub(super) fn crew(lines: &[String]) -> Option<String> {
    let mut team = Crew::default();
    let mut rest = Vec::new();
    for s in lines {
        if re!(r"\b(?:could|can|would) (?:[a-z]+ (?:an?|the|it)|take|need) ").is_match(s) {
            team.paces(s)?;
        } else {
            rest.push(s.as_str());
        }
    }
    let n = team.names.len();
    if !(1..=8).contains(&n) || team.verb.is_none() {
        return None;
    }
    let mut events: Vec<Event> = Vec::new();
    let mut gone: Vec<(usize, i128)> = Vec::new();
    let mut expect = None;
    let (mut asked, mut layout) = (false, false);
    for s in rest {
        if let Some(found) = form(s) {
            if found != Form::Clock || layout {
                return None;
            }
            layout = true;
            continue;
        }
        if re!(
            r"^when(?:ever)? (?:they|two or more|several)(?: of them)? work (?:at the same time|together|side by side),? their (?:paces|rates|speeds|efforts) (?:simply |just )?(?:add|add up|combine)$"
        )
        .is_match(s)
            || re!(
                r"^their (?:paces|rates|speeds|efforts) (?:simply |just )?(?:add|add up|combine) when(?:ever)? they work (?:at the same time|together|side by side)$"
            )
            .is_match(s)
        {
            continue;
        }
        if let Some(c) = re!(
            r"^(?:at what time|what time|when) (?:(?:is|will) the ([a-z]+) (?:be )?(?:fully |completely )?([a-z]+)|does the ([a-z]+) (?:finish|end)|do they finish(?: (?:[a-z]+ )?the ([a-z]+))?)$"
        )
        .captures(s)
        {
            let noun = c.get(1).or(c.get(3)).or(c.get(4));
            let ended = c.get(2).is_none_or(|m| team.done_word(m.as_str()));
            if asked || !ended || noun.is_some_and(|m| !team.job_word(m.as_str())) {
                return None;
            }
            asked = true;
            continue;
        }
        // "leaves at 10:00 and does not return" is leaving for good.
        let settled = re!(
            r" at (\d{1,2}:\d\d),? and (?:does not|doesn't|never) (?:return|returns|come back|comes back)"
        )
        .replace_all(s, " for good at $1");
        let mut head = settled.as_ref();
        if let Some(c) = re!(
            r"^(?:(.+?)(?:,? and|,) )?(?:from then on|from that point on|after that|after which|thereafter),? (.+?) (?:work|works|keep working|keeps working|carry on|carries on|continue|continues)(?: together| without stopping)? until the ([a-z]+) is (?:finished|done|complete|completed)$"
        )
        .captures(head)
        {
            if expect.is_some() || !team.job_word(c.get(3)?.as_str()) {
                return None;
            }
            expect = Some(match c.get(2)?.as_str() {
                "they" => Expect::Any,
                "both" => Expect::Count(2),
                "he" | "she" => Expect::Count(1),
                who => match who.strip_prefix("all ").and_then(count) {
                    Some(k) => Expect::Count(usize::try_from(k).ok()?),
                    None => Expect::Set(team.party(who)?),
                },
            });
            match c.get(1) {
                Some(m) => head = m.as_str(),
                None => continue,
            }
        }
        if let Some(c) = re!(
            r"^(.+?) (?:carry on|carries on|continue|continues|keep going|keeps going|keep working|keeps working|work on|works on|work|works) until (\d{1,2}:\d\d),? when (both|they both|both of them|the two|they|he|she|each|all|all [a-z]+|all of them) (?:stop|stops|break|breaks|pause|pauses)( .+)?$"
        )
        .captures(head)
        {
            let who = team.party(c.get(1)?.as_str())?;
            let fits = match c.get(3)?.as_str() {
                "both" | "they both" | "both of them" | "the two" => who.len() == 2,
                "he" | "she" => who.len() == 1,
                "they" | "each" | "all" | "all of them" => who.len() >= 2,
                all => all.strip_prefix("all ").and_then(count) == i128::try_from(who.len()).ok(),
            };
            let tail = c.get(4).map(|m| m.as_str());
            if !fits || !team.padded(tail, &["for", "lunch", "a", "break", "rest", "the"]) {
                return None;
            }
            let at = clock(c.get(2)?.as_str())?;
            events.extend(who.into_iter().map(|i| (at, i, false)));
            continue;
        }
        if let Some(c) = re!(
            r"^(.+?) (?:takes?|has|have) (?:a |an )?(?:lunch |tea |coffee |short |rest |meal |dinner )?break from (\d{1,2}:\d\d) (?:to|until|till) (\d{1,2}:\d\d)$"
        )
        .captures(head)
        {
            let (from, to) = (clock(c.get(2)?.as_str())?, clock(c.get(3)?.as_str())?);
            if from >= to {
                return None;
            }
            for i in team.party(c.get(1)?.as_str())? {
                events.push((from, i, false));
                events.push((to, i, true));
            }
            continue;
        }
        for clause in timed_clauses(head)? {
            let moved;
            let clause = match re!(r"^at (\d{1,2}:\d\d),? (.+)$").captures(clause) {
                Some(c) => {
                    moved = format!("{} at {}", c.get(2)?.as_str(), c.get(1)?.as_str());
                    moved.as_str()
                }
                None => clause,
            };
            if let Some(c) = re!(
                r"^(.+?) (?:start|starts|begin|begins|join|joins|resume|resumes|return|returns|come back|comes back|is back|are back|get back|gets back|restart|restarts|rejoin|rejoins)( .+)? at (\d{1,2}:\d\d)$"
            )
            .captures(clause)
            {
                let extra = ["to", "on", "the", "it", "them", "in", "again", "back", "together"];
                if !team.padded(c.get(2).map(|m| m.as_str()), &extra) {
                    return None;
                }
                let at = clock(c.get(3)?.as_str())?;
                events.extend(team.party(c.get(1)?.as_str())?.into_iter().map(|i| (at, i, true)));
            } else if let Some(c) = re!(
                r"^(.+?) (?:leave|leaves|stop|stops|go home|goes home|quit|quits|depart|departs)( .+)? at (\d{1,2}:\d\d)$"
            )
            .captures(clause)
            {
                let tail = c.get(2).map(|m| m.as_str());
                let extra = ["for", "good", "the", "day", "lunch", "a", "break", "permanently"];
                if !team.padded(tail, &extra) {
                    return None;
                }
                let at = clock(c.get(3)?.as_str())?;
                let leaves = tail.is_some_and(|t| {
                    t.ends_with(" good") || t.ends_with(" day") || t.ends_with(" permanently")
                });
                for i in team.party(c.get(1)?.as_str())? {
                    events.push((at, i, false));
                    if leaves {
                        gone.push((i, at));
                    }
                }
            } else {
                let c = re!(
                    r"^(.+?) (?:carry on|carries on|continue|continues|keep going|keeps going|keep working|keeps working|work on|works on|work|works) until (\d{1,2}:\d\d)$"
                )
                .captures(clause)?;
                let at = clock(c.get(2)?.as_str())?;
                events.extend(team.party(c.get(1)?.as_str())?.into_iter().map(|i| (at, i, false)));
            }
        }
    }
    if !asked || !layout {
        return None;
    }
    let start = events.iter().map(|e| e.0).min()?;
    let returned =
        |who: usize, after: i128| events.iter().any(|e| e.1 == who && e.2 && e.0 > after);
    let idle = (0..n).any(|i| !events.iter().any(|e| e.1 == i));
    if idle || gone.iter().any(|(who, at)| returned(*who, *at)) {
        return None;
    }
    let (done, on) = finish(start, &team.rates, &vec![false; n], &events)?;
    let working: Vec<usize> = (0..n).filter(|i| on.get(*i) == Some(&true)).collect();
    let agrees = match expect {
        None | Some(Expect::Any) => true,
        Some(Expect::Count(k)) => working.len() == k,
        Some(Expect::Set(mut who)) => {
            who.sort_unstable();
            who == working
        }
    };
    if !agrees {
        return None;
    }
    hhmm(done.whole()?)
}
