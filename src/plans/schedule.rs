//! Projects made of tasks with durations and prerequisites: the shortest
//! finish, the spare time of one task, and the finish with few workers.
use super::timetable::{earliest, longest_after, shared};
use super::{
    agree, assign, count, entries, names, object, once, same_noun, wants_digits, wants_object,
    Sentence,
};

const MAX_TASKS: usize = 26;
/// Commas in one sentence that are tried as statement boundaries.
const MAX_CUTS: usize = 16;

#[derive(Default, Clone)]
struct Job<'a> {
    /// What the tasks make up, e.g. "project".
    whole: Option<&'a str>,
    stated: Option<usize>,
    tasks: Vec<(&'a str, u64)>,
    units: Vec<Option<&'a str>>,
    needs: Vec<(&'a str, Vec<&'a str>)>,
    /// Tasks said to have no prerequisites.
    free: Option<Vec<&'a str>>,
    ruled: bool,
    unlimited: bool,
    workers: Option<(usize, &'a str)>,
    unbroken: bool,
    any_worker: bool,
    worker_nouns: Vec<&'a str>,
}

impl<'a> Job<'a> {
    // A sentence may join several statements with commas; the longest
    // leading statement is taken first. Each try works on a copy so that a
    // failed reading leaves nothing behind.
    fn absorb(&mut self, text: &'a str) -> Option<()> {
        let mut rest = text;
        for _ in 0..8 {
            let mut cuts: Vec<usize> = rest.match_indices(", ").map(|(at, _)| at).collect();
            if cuts.len() > MAX_CUTS {
                cuts.clear();
            }
            cuts.push(rest.len());
            let (trial, cut) = cuts.into_iter().rev().find_map(|cut| {
                let mut trial = self.clone();
                trial.statement(rest.get(..cut)?)?;
                Some((trial, cut))
            })?;
            *self = trial;
            let Some(tail) = rest.get(cut + 2..) else {
                return Some(());
            };
            rest = tail.strip_prefix("and ").unwrap_or(tail);
        }
        None
    }

    fn statement(&mut self, text: &'a str) -> Option<()> {
        let known = self.intro(text).is_some()
            || self.listing(text).is_some()
            || self.durations(text).is_some()
            || self.rule(text).is_some()
            || self.links(text).is_some()
            || self.starters(text).is_some()
            || self.crew(text).is_some();
        known.then_some(())
    }

    // "A project has nine tasks", optionally followed by the durations or
    // by entries that give each task's duration and prerequisites.
    fn intro(&mut self, text: &'a str) -> Option<()> {
        let found = re!(
            r"(?i)^(?:a|the|one|this) ([a-z]+) (?:has|consists of|is made up of|comprises|involves|is split into) ([a-z]+|\d+) (?:tasks|activities|steps|stages)(?: with (?:these|the following) durations(?:,? in ([a-z]+))?: (.+)|: (.+))?$"
        )
        .captures(text)?;
        once(&mut self.whole, found.get(1)?.as_str())?;
        once(&mut self.stated, count(found.get(2)?.as_str())?)?;
        match (found.get(4), found.get(5)) {
            (Some(list), _) => self.table(list.as_str(), found.get(3).map(|unit| unit.as_str())),
            (_, Some(list)) => self.combined(list.as_str()),
            _ => Some(()),
        }
    }

    // "The tasks of a project are: A (3 days), B (2 days, after A), ...".
    fn listing(&mut self, text: &'a str) -> Option<()> {
        let found = re!(
            r"(?i)^the (?:tasks|activities|steps|stages) (?:of|in|for) (?:a|the|this) ([a-z]+) are(?: as follows)?: (.+)$"
        )
        .captures(text)?;
        once(&mut self.whole, found.get(1)?.as_str())?;
        self.combined(found.get(2)?.as_str())
    }

    fn add(
        &mut self,
        task: &'a str,
        length: &str,
        unit: Option<&'a str>,
        needs: Option<&'a str>,
    ) -> Option<()> {
        let length: u64 = length.parse().ok()?;
        if length == 0 || self.tasks.len() >= MAX_TASKS {
            return None;
        }
        self.tasks.push((task, length));
        self.units.push(unit);
        if let Some(needs) = needs {
            self.needs.push((task, names(needs)?));
        }
        Some(())
    }

    // Entries that carry a duration and perhaps prerequisites, written as
    // "B (2 days, after A)" or as "B takes 2 days and needs A; ...".
    fn combined(&mut self, list: &'a str) -> Option<()> {
        if !self.tasks.is_empty() {
            return None;
        }
        if !list.contains('(') {
            for entry in list.split(';') {
                let found = re!(
                    r"(?i)^(?:and )?(?:task )?([a-z][a-z0-9]*)(?: takes| lasts| ?:| needs| requires)? (\d{1,5})(?: ([a-z]+))??(?:,? (?:and |but |then )?(?:needs|requires|depends on|follows|comes after|must follow|waits for|after|can start only after|starts after) (.+))?$"
                )
                .captures(entry.trim())?;
                self.add(
                    found.get(1)?.as_str(),
                    found.get(2)?.as_str(),
                    found.get(3).map(|unit| unit.as_str()),
                    found.get(4).map(|needs| needs.as_str()),
                )?;
            }
            return Some(());
        }
        // The bracketed entries must follow one another without gaps.
        let mut end = 0;
        for found in re!(
            r"(?i)(?:^|[,;] (?:and )?| and )(?:task )?([a-z][a-z0-9]*) \((\d{1,5})(?: ([a-z]+))?(?:[,;]? (?:and )?(?:after|needs|requires|following|follows|depends on) ([^()]+))?\)"
        )
        .captures_iter(list)
        {
            let all = found.get(0)?;
            if all.start() != end {
                return None;
            }
            end = all.end();
            self.add(
                found.get(1)?.as_str(),
                found.get(2)?.as_str(),
                found.get(3).map(|unit| unit.as_str()),
                found.get(4).map(|needs| needs.as_str()),
            )?;
        }
        (end == list.len() && !self.tasks.is_empty()).then_some(())
    }

    fn durations(&mut self, text: &'a str) -> Option<()> {
        let found = re!(
            r"(?i)^(?:their|the|task|the task|the tasks') durations(?:,? in ([a-z]+),?)?(?: are(?: as follows)?)?: (.+)$"
        )
        .captures(text)?;
        self.table(
            found.get(2)?.as_str(),
            found.get(1).map(|unit| unit.as_str()),
        )
    }

    // "A 4, B 6 and C 3": one duration per task.
    fn table(&mut self, list: &'a str, unit: Option<&'a str>) -> Option<()> {
        if !self.tasks.is_empty() {
            return None;
        }
        self.units.push(unit);
        for entry in entries(list) {
            let found = re!(
                r"(?i)^(?:task )?([a-z][a-z0-9]*)(?: ?:| ?=| takes| lasts)? \(?(\d{1,5})(?: ?([a-z]+))?\)?$"
            )
            .captures(entry)?;
            self.add(
                found.get(1)?.as_str(),
                found.get(2)?.as_str(),
                found.get(3).map(|unit| unit.as_str()),
                None,
            )?;
        }
        (!self.tasks.is_empty()).then_some(())
    }

    // "A task can start only when all its prerequisites are finished",
    // optionally followed by the prerequisite list.
    fn rule(&mut self, text: &'a str) -> Option<()> {
        let (head, list) = match text.split_once(": ") {
            Some((head, list)) => (head, Some(list)),
            None => (text, None),
        };
        if self.ruled
            || !re!(
                r"(?i)^(?:a|each|every|any) task (?:can|may) (?:start|begin) only (?:when|after|once) (?:all(?: of)? )?(?:its prerequisites|its predecessors|the tasks it depends on|the tasks it needs|the tasks before it) (?:are|have)(?: all)?(?: been)? (?:finished|complete|completed|done)$"
            )
            .is_match(head)
        {
            return None;
        }
        self.ruled = true;
        match list {
            Some(list) => self.links(list),
            None => Some(()),
        }
    }

    // "C needs A; E needs B and C": each entry runs up to the next task
    // that is followed by a dependency verb.
    fn links(&mut self, text: &'a str) -> Option<()> {
        let heads: Vec<(usize, usize, &str)> = re!(
            r"(?i)(?:^|[;,] (?:and )?| and )(?:task )?([a-z][a-z0-9]*) (?:needs|requires|depends on|follows|comes after|must follow|waits for) "
        )
        .captures_iter(text)
        .filter_map(|found| {
            let all = found.get(0)?;
            Some((all.start(), all.end(), found.get(1)?.as_str()))
        })
        .collect();
        if heads.first()?.0 != 0 {
            return None;
        }
        for (at, &(_, from, task)) in heads.iter().enumerate() {
            let until = heads.get(at + 1).map_or(text.len(), |next| next.0);
            let list = text.get(from..until)?;
            let list = list.strip_prefix("tasks ").unwrap_or(list);
            self.needs.push((task, names(list)?));
        }
        Some(())
    }

    // "A and B have no prerequisites."
    fn starters(&mut self, text: &'a str) -> Option<()> {
        if re!(
            r"(?i)^(?:any number of tasks (?:may|can) (?:run|be done|be worked on|proceed|be in progress|be carried out) (?:at the same time|in parallel|simultaneously|at once|together)|there is no limit on (?:how many|the number of) tasks (?:that )?(?:can |may )?(?:run|running|be in progress|in progress) at (?:once|the same time))$"
        )
        .is_match(text)
        {
            if self.unlimited {
                return None;
            }
            self.unlimited = true;
            return Some(());
        }
        let found = re!(
            r"(?i)^(?:tasks? )?(.+?) (?:have|has|need|needs) no (?:prerequisites?|predecessors?)(?: at all)?$"
        )
        .captures(text)?;
        once(&mut self.free, names(found.get(1)?.as_str())?)
    }

    // The number of workers and the rules they work by.
    fn crew(&mut self, text: &'a str) -> Option<()> {
        if let Some(found) = re!(
            r"(?i)^(?:(?:only |just )?([a-z]+|\d+) ([a-z]+) (?:are|is) available(?: to do (?:them|the work|the tasks))?|there (?:are|is) (?:only |just )?([a-z]+|\d+) ([a-z]+)(?: available)?)$"
        )
        .captures(text)
        {
            let number = count(found.get(1).or(found.get(3))?.as_str())?;
            return once(
                &mut self.workers,
                (number, found.get(2).or(found.get(4))?.as_str()),
            );
        }
        if let Some(found) = re!(
            r"(?i)^each task is (?:done|carried out|performed|handled) by (?:one|a single|just one|exactly one) ([a-z]+)(?: alone)?( from start to finish)?(,? without (?:a break|interruption|stopping|a pause|pausing))?$"
        )
        .captures(text)
        {
            // Only an uninterrupted task fits the timetable search.
            if self.unbroken || (found.get(2).is_none() && found.get(3).is_none()) {
                return None;
            }
            self.unbroken = true;
            self.worker_nouns.push(found.get(1)?.as_str());
            return Some(());
        }
        if let Some(found) = re!(
            r"(?i)^(?:a|each|every) ([a-z]+) (?:does|can do|handles|works on|can work on)(?: only| just)? one task at a time$"
        )
        .captures(text)
        {
            self.worker_nouns.push(found.get(1)?.as_str());
            return Some(());
        }
        let found = re!(r"(?i)^(?:either|any|each|every) ([a-z]+) can do any(?: of the)? tasks?$")
            .captures(text)?;
        if self.any_worker {
            return None;
        }
        self.any_worker = true;
        self.worker_nouns.push(found.get(1)?.as_str());
        Some(())
    }
}

struct Ask<'a> {
    whole: Option<&'a str>,
    units: Vec<Option<&'a str>>,
    /// Whether the question asks for the critical path by name.
    path: bool,
    /// The task whose spare time is asked for, and the question's halves.
    spare: Option<(&'a str, [&'a str; 2])>,
}

fn question(sentence: &str) -> Option<Ask<'_>> {
    let found = re!(
        r"(?i)^(?:what is the (?:shortest|least|minimum|smallest)(?: possible)? (?:duration|length|time|completion time)(?: in (?P<u1>[a-z]+))? (?:of|for|(?:needed |required )?to (?:complete|finish)) the (?:whole |entire |complete )?(?P<w1>[a-z]+)(?:,? in (?P<u2>[a-z]+))?|what is the (?:least|smallest|minimum|fewest) number of (?P<u3>[a-z]+) (?:(?:in|after) which the (?:whole |entire |complete )?(?P<w2>[a-z]+) can be (?:completed|finished|done)|(?:needed|required|it takes) to (?:complete|finish) the (?:whole |entire |complete )?(?P<w3>[a-z]+))|what is the earliest(?: time)?(?: that)? the (?:whole |entire |complete )?(?P<w4>[a-z]+) can (?:finish|be finished|be completed|be done|end)(?:,? in (?P<u4>[a-z]+))?|what is the length(?: in (?P<u5>[a-z]+))? of the critical path(?:,? in (?P<u6>[a-z]+))?|how many (?P<u7>[a-z]+) (?:does|will) the (?:whole |entire |complete )?(?P<w5>[a-z]+) take at (?:the )?(?:least|minimum|shortest))(?P<rest>,? and .*)?$"
    )
    .captures(sentence)?;
    let mut ask = Ask {
        whole: ["w1", "w2", "w3", "w4", "w5"]
            .into_iter()
            .find_map(|group| found.name(group))
            .map(|whole| whole.as_str()),
        units: ["u1", "u2", "u3", "u4", "u5", "u6", "u7"]
            .into_iter()
            .map(|group| found.name(group).map(|unit| unit.as_str()))
            .collect(),
        path: sentence.to_ascii_lowercase().contains("critical path"),
        spare: None,
    };
    let Some(rest) = found.name("rest") else {
        return Some(ask);
    };
    let tail = re!(
        r"(?i)^,? and (?:by )?how many ([a-z]+)(?: at most| at the most)? (?:could|can|may|might) (?:task )?([a-z][a-z0-9]*)(?: alone| by itself| on its own)? (?:take longer(?: than stated| than planned)?|overrun|run over|be delayed|slip)(?: at most)? without (?:lengthening|increasing|extending|delaying|changing|affecting) (?:that|the|this)(?: shortest| minimum| least| overall| total| whole| entire)? (?:duration|time|length|completion time|finish|[a-z]+)$"
    )
    .captures(rest.as_str())?;
    ask.units.push(tail.get(1).map(|unit| unit.as_str()));
    let parts = [sentence.get(..rest.start())?, rest.as_str()];
    ask.spare = Some((tail.get(2)?.as_str(), parts));
    Some(ask)
}

pub(super) fn plan(sentences: &[Sentence]) -> Option<String> {
    let mut job = Job::default();
    let (mut ask, mut digits, mut keys) = (None, None, None);
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            once(&mut ask, question(text)?)?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(found) = wants_object(text) {
            once(&mut keys, found)?;
        } else {
            job.absorb(text)?;
        }
    }
    let ask = ask?;
    let index = |name: &str| {
        job.tasks
            .iter()
            .position(|(task, _)| task.eq_ignore_ascii_case(name))
    };
    let total = job.tasks.len();
    let distinct = job
        .tasks
        .iter()
        .enumerate()
        .all(|(at, (task, _))| index(task) == Some(at));
    let mut units = job.units.clone();
    units.extend(ask.units);
    if total == 0
        || !distinct
        || job.stated.is_some_and(|stated| stated != total)
        || !agree(&[job.whole, ask.whole])
        || !agree(&units)
    {
        return None;
    }
    // needs[i] is the set of tasks that task i waits for.
    let mut needs = vec![0u32; total];
    let mut seen = 0u32;
    for (task, list) in &job.needs {
        let at = index(task)?;
        if seen & (1 << at) != 0 {
            return None;
        }
        seen |= 1 << at;
        for name in list {
            let before = index(name)?;
            let slot = needs.get_mut(at)?;
            if before == at || *slot & (1 << before) != 0 {
                return None;
            }
            *slot |= 1 << before;
        }
    }
    if let Some(free) = &job.free {
        let mut stated = 0u32;
        for name in free {
            stated |= 1 << index(name)?;
        }
        let actual = (0..total)
            .filter(|at| needs.get(*at) == Some(&0))
            .fold(0u32, |set, at| set | 1 << at);
        if stated != actual || stated.count_ones() as usize != free.len() {
            return None;
        }
    }
    let lengths: Vec<u64> = job.tasks.iter().map(|(_, length)| *length).collect();
    let (start, finish) = earliest(&lengths, &needs)?;
    let duration = finish.iter().copied().max()?;
    if let Some((workers, noun)) = job.workers {
        let ruled = job.unbroken && job.any_worker && !job.unlimited;
        let nouns = job.worker_nouns.iter().all(|other| same_noun(other, noun));
        // A critical path ignores how many workers there are.
        let fits = ask.spare.is_none() && !ask.path && keys.is_none();
        if !ruled || !nouns || workers == 0 || !fits {
            return None;
        }
        digits?;
        if workers >= total {
            return Some(duration.to_string());
        }
        return Some(shared(&lengths, &needs, workers)?.to_string());
    }
    if job.unbroken || job.any_worker || !job.worker_nouns.is_empty() {
        return None;
    }
    let Some((task, parts)) = ask.spare else {
        if keys.is_some() {
            return None;
        }
        digits?;
        return Some(duration.to_string());
    };
    if digits.is_some() {
        return None;
    }
    let keys = keys?;
    let order = assign(
        &keys,
        parts,
        [
            &[
                "duration", "time", "length", "total", "finish", "shortest", "minimum", "least",
            ],
            &[
                "overrun", "slack", "float", "delay", "spare", "margin", "extra", "leeway", "slip",
            ],
        ],
    )?;
    // The spare time of a task is how late it may start without pushing
    // the finish, which is the finish minus the longest chain through it.
    let at = index(task)?;
    let after = longest_after(&lengths, &needs, &start)?;
    let through = finish.get(at)?.checked_add(*after.get(at)?)?;
    let values = [duration, duration.checked_sub(through)?];
    let pairs: Vec<(&str, u64)> = keys
        .iter()
        .zip(order)
        .filter_map(|(key, part)| Some((key.as_str(), *values.get(part)?)))
        .collect();
    object(&pairs)
}
