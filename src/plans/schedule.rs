//! Projects made of tasks with durations and prerequisites: the shortest
//! finish, the spare time of one task, and the finish with few workers.
use super::read::{reply, ruled, Piece, Reply, Taken};
use super::timetable::{earliest, longest_after, shared};
use super::{assign, object, once, same_noun, Sentence};
use std::ops::Range;

const MAX_TASKS: usize = 26;
const TIMES: [&str; 9] = [
    "second", "minute", "hour", "day", "week", "month", "year", "shift", "quarter",
];
const TASK_NOUNS: [&str; 12] = [
    "task",
    "tasks",
    "job",
    "jobs",
    "step",
    "steps",
    "stage",
    "stages",
    "activity",
    "activities",
    "operation",
    "operations",
];

fn time_unit(word: &str) -> Option<&'static str> {
    TIMES.iter().copied().find(|unit| same_noun(unit, word))
}

/// Rule words of working life: who may do what, and when nobody works.
#[rustfmt::skip]
const SHIFTS: &[&str] = &[
    "qualified", "trained", "skilled", "specialist", "licensed", "certified", "apprentice",
    "weekend", "weekends", "holiday", "holidays", "overtime", "shift", "shifts", "night",
    "nights", "overnight", "skipped", "idle", "absent", "sick", "slower", "faster", "speed",
    "rate", "lag", "deadline", "priority", "urgent", "lunch", "daily",
];

/// Every word a sentence may use to say that a task waits for the tasks
/// it depends on.
#[rustfmt::skip]
const RULE: &[&str] = &[
    "a", "an", "the", "task", "tasks", "job", "jobs", "step", "steps", "stage", "stages",
    "activity", "activities", "can", "may", "must", "cannot", "only", "start", "begin",
    "started", "begun", "be", "when", "once", "after", "until", "before", "all", "of", "its",
    "their", "it", "they", "that", "which", "prerequisites", "prerequisite", "predecessors",
    "dependencies", "are", "is", "have", "has", "been", "finished", "complete", "completed",
    "done", "over", "ended", "depends", "depend", "on", "needs", "need", "requires", "require",
    "relies", "rely", "some", "others", "other", "wait", "waits", "for", "each", "every", "no",
    "first", "to", "come", "comes", "as", "follows", "in", "and", "these", "those", "them",
    "one", "ones", "listed", "below", "here", "whole", "work", "proceed", "go", "ahead",
    "commence", "earlier", "preceding", "previous",
];

/// One entry of the duration list, as spans of its sentence.
struct Row {
    name: Range<usize>,
    length: u64,
    unit: Option<Range<usize>>,
    needs: Vec<Range<usize>>,
}

fn span(found: &regex::Captures, group: usize, base: usize) -> Option<Range<usize>> {
    let m = found.get(group)?;
    Some(base + m.start()..base + m.end())
}

// The entries from `start` on: "A 4, B 6", "A takes 3 days; B takes 2 days
// and needs A" or "A (3 days), B (2 days, after A)".
fn run(low: &str, start: usize) -> (usize, Vec<Row>) {
    let plain = re!(
        r"^(?:and )?(?:task |job |step |activity |stage )?([a-z][a-z0-9]{0,11})(?: ?:| ?=| takes| lasts| needs| requires| is| -)? (\d{1,5})\b(?: ?([a-z]+)\b)?"
    );
    let round = re!(
        r"^(?:and )?(?:task |job |step |activity |stage )?([a-z][a-z0-9]{0,11}) \((\d{1,5})(?: ?([a-z]+))?(?:[,;]? (?:and )?(?:after|needs|requires|following|follows|depends on|relies on) ([^()]+))?\)"
    );
    let tail = re!(
        r"^(?:,| and| but| then)* (?:needs|requires|depends on|relies on|follows|comes after|must follow|waits for|after|can start only after|starts after) "
    );
    let name = re!(r"^[a-z][a-z0-9]{0,11}\b");
    let gap = re!(r"^(?:, and |; and |, |; | and )");
    let between = re!(r"^(?:, and |, | and )");
    let mut rows: Vec<Row> = Vec::new();
    let (mut at, mut end) = (start, start);
    while rows.len() <= MAX_TASKS {
        let Some(rest) = low.get(at..) else {
            break;
        };
        let (found, bracketed) = match (round.captures(rest), plain.captures(rest)) {
            (Some(found), _) => (found, true),
            (None, Some(found)) => (found, false),
            _ => break,
        };
        let (Some(named), Some(length), Some(all)) = (
            span(&found, 1, at),
            found.get(2).and_then(|m| m.as_str().parse::<u64>().ok()),
            found.get(0),
        ) else {
            break;
        };
        let mut row = Row {
            name: named,
            length,
            unit: span(&found, 3, at),
            needs: Vec::new(),
        };
        end = at + all.end();
        // "3 and B 2": the word after the number joins two entries.
        let joined = !bracketed && matches!(found.get(3).map(|m| m.as_str()), Some("and"));
        if joined {
            row.unit = None;
        }
        if let Some(list) = found.get(4) {
            let base = at + list.start();
            for word in re!(r"[a-z][a-z0-9]*").find_iter(list.as_str()) {
                if word.as_str() != "and" {
                    row.needs.push(base + word.start()..base + word.end());
                }
            }
        } else if let Some(lead) = low.get(end..).and_then(|rest| tail.find(rest)) {
            if !joined && !bracketed {
                let mut cursor = end + lead.end();
                while let Some(found) = low.get(cursor..).and_then(|rest| name.find(rest)) {
                    // A name that opens the next entry is not a prerequisite.
                    let opens = low
                        .get(cursor..)
                        .is_some_and(|rest| plain.is_match(rest) || round.is_match(rest));
                    if opens && !row.needs.is_empty() {
                        break;
                    }
                    row.needs.push(cursor..cursor + found.end());
                    end = cursor + found.end();
                    match low.get(end..).and_then(|rest| between.find(rest)) {
                        Some(sep) => cursor = end + sep.end(),
                        None => break,
                    }
                }
            }
        }
        rows.push(row);
        at = match low.get(end..).and_then(|rest| gap.find(rest)) {
            Some(sep) => end + sep.end(),
            None if joined => end + 1,
            None => break,
        };
    }
    (end, rows)
}

/// The first run of two or more duration entries in a sentence.
fn rows(low: &str) -> Option<(Range<usize>, Vec<Row>)> {
    let opening = re!(
        r"\b(?:task |job |step |activity |stage )?[a-z][a-z0-9]{0,11}(?: ?:| ?=| takes| lasts| needs| requires| is| -)? \(?\d{1,5}\b"
    );
    let mut from = 0;
    for _ in 0..12 {
        let found = opening.find(low.get(from..)?)?;
        let start = from + found.start();
        let (end, rows) = run(low, start);
        if rows.len() >= 2 {
            return Some((start..end, rows));
        }
        from += found.end();
    }
    None
}

struct Job {
    names: Vec<String>,
    lengths: Vec<u64>,
    /// needs[i] is the set of tasks that task i waits for.
    needs: Vec<u32>,
    units: Vec<&'static str>,
}

impl Job {
    fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|known| known == name)
    }

    fn wait(&mut self, task: usize, before: usize) -> Option<()> {
        let slot = self.needs.get_mut(task)?;
        if task == before || *slot & (1 << before) != 0 {
            return None;
        }
        *slot |= 1 << before;
        Some(())
    }

    /// Task names joined by commas and "and" from `from` on. A name for
    /// which `opens` holds begins the next statement and ends the list.
    fn listed(&self, piece: &Piece, from: usize, opens: &regex::Regex) -> (Vec<usize>, usize) {
        let name = re!(r"^(?:tasks? |jobs? |steps? |stages? )?([a-z][a-z0-9]{0,11})\b");
        let between = re!(r"^(?:, and |, | and )");
        let (mut out, mut at, mut end) = (Vec::new(), from, from);
        while let Some(rest) = piece.low().get(at..) {
            let Some(found) = name.captures(rest).and_then(|found| span(&found, 1, at)) else {
                break;
            };
            let Some(task) = self.index(piece.original(found.clone())) else {
                break;
            };
            if !out.is_empty() && opens.is_match(rest) {
                break;
            }
            out.push(task);
            end = found.end;
            match piece.low().get(end..).and_then(|rest| between.find(rest)) {
                Some(sep) => at = end + sep.end(),
                None => break,
            }
        }
        (out, end)
    }
}

// The duration list, wherever it stands, with any prerequisites written
// inside its entries: one sentence with every task, or a sentence a task.
fn job(pieces: &mut [Piece]) -> Option<Job> {
    let mut groups: Vec<(usize, Range<usize>, Vec<Row>)> = Vec::new();
    let listed = pieces
        .iter()
        .enumerate()
        .find_map(|(at, piece)| Some((at, rows(piece.low())?)));
    match listed {
        Some((at, (range, rows))) => groups.push((at, range, rows)),
        None => {
            for (at, piece) in pieces.iter().enumerate() {
                let (end, rows) = run(piece.low(), 0);
                if rows.len() == 1 && end == piece.low().len() {
                    groups.push((at, 0..end, rows));
                }
            }
            if groups.len() < 2 {
                return None;
            }
        }
    }
    let mut job = Job {
        names: Vec::new(),
        lengths: Vec::new(),
        needs: Vec::new(),
        units: Vec::new(),
    };
    let total: usize = groups.iter().map(|(_, _, rows)| rows.len()).sum();
    if total > MAX_TASKS {
        return None;
    }
    let mut written = 0;
    for (at, _, rows) in &groups {
        let piece = pieces.get(*at)?;
        for row in rows {
            let name = piece.original(row.name.clone());
            if row.length == 0 || job.index(name).is_some() {
                return None;
            }
            job.names.push(name.to_string());
            job.lengths.push(row.length);
            job.needs.push(0);
            if let Some(unit) = &row.unit {
                job.units.push(time_unit(
                    &piece.original(unit.clone()).to_ascii_lowercase(),
                )?);
                written += 1;
            }
        }
    }
    // Units are written on every entry or on none.
    if written != 0 && written != total {
        return None;
    }
    let mut task = 0;
    for (at, _, rows) in &groups {
        let piece = pieces.get(*at)?;
        for row in rows {
            for need in &row.needs {
                let before = job.index(piece.original(need.clone()))?;
                job.wait(task, before)?;
            }
            task += 1;
        }
    }
    for (at, range, _) in groups {
        pieces.get_mut(at)?.cross(range);
    }
    Some(job)
}

// "A and B have no prerequisites", "J and K rely on nothing": the tasks
// said to wait for nothing, as one set.
fn starters(piece: &mut Piece, job: &Job) -> Option<Option<u32>> {
    let pattern = re!(
        r"\b(?:(?:tasks?|jobs?|steps?|stages?|activities) )?([a-z][a-z0-9]{0,11}(?:(?:, and |, | and )[a-z][a-z0-9]{0,11})*) (?:(?:have|has|need|needs|rely on|relies on|depend on|depends on|require|requires|wait for|waits for|wait on|waits on|follow|follows) (?:nothing|none|no other|no)(?: prerequisites?| predecessors?| dependencies| requirements| [a-z]+)?(?: at all)?|(?:can|may) (?:start|begin|be started)(?: right| straight)? (?:immediately|at once|away|at any time|at time zero|from the outset|at the outset|on day one))"
    );
    let mut from = 0;
    for _ in 0..8 {
        let Some(found) = piece
            .low()
            .get(from..)
            .and_then(|rest| pattern.captures(rest))
        else {
            break;
        };
        let (all, names) = (span(&found, 0, from)?, span(&found, 1, from)?);
        drop(found);
        if piece.swallowed(pattern, from, all.clone()) {
            return None;
        }
        from = all.end;
        let mut set = 0u32;
        let mut known = true;
        for word in re!(r"[A-Za-z][A-Za-z0-9]*").find_iter(piece.original(names)) {
            match job.index(word.as_str()) {
                Some(task) if set & (1 << task) == 0 => set |= 1 << task,
                None if word.as_str() == "and" => {}
                _ => known = false,
            }
        }
        if known {
            piece.cross(all);
            return Some(Some(set));
        }
    }
    Some(None)
}

// "C needs A", "E depends on B and C", "A precedes C and D": every such
// statement in the sentence is read and crossed out.
fn waits(piece: &mut Piece, job: &mut Job) -> Option<()> {
    let pattern = re!(
        r"\b(?:(?:tasks?|jobs?|steps?|stages?|activities) )?([a-z][a-z0-9]{0,11}(?:(?:, and |, | and )[a-z][a-z0-9]{0,11})*) (?:(needs?|requires?|depends? on|relies on|rely on|follows?|comes? after|must follow|must come after|waits? for|waits? on|must wait for|has to wait for|is after|can(?: only)? (?:start|begin)(?: only)? (?:after|once|when)|(?:cannot|can't|may not) (?:start|begin) (?:until|before)|starts after|begins after|is preceded by|has (?:the )?prerequisites?|is held up by)|(precedes?|comes? before|must precede|must come before|is needed (?:by|for)|is required (?:by|for)|must (?:be done|finish|be finished|be completed|end) before|is a prerequisite (?:of|for)|unlocks|enables|is followed by|goes before)) "
    );
    // A name with a verb straight after it opens the next statement.
    let opens = re!(
        r"^(?:tasks? |jobs? |steps? |stages? )?[a-z][a-z0-9]{0,11} (?:needs?|requires?|depends? on|relies on|rely on|follows?|comes? after|must |waits? |is |can |cannot |can't |may |starts |begins |has |precedes?|comes? before|unlocks|enables|goes before|takes|lasts|\(?\d)"
    );
    let done = re!(
        r"^ (?:(?:is|are|has|have)(?: both| all| each)?(?: been)? (?:finished|done|complete|completed|over)|finish|finishes|end|ends)\b"
    );
    let mut from = 0;
    for _ in 0..64 {
        let Some(found) = piece
            .low()
            .get(from..)
            .and_then(|rest| pattern.captures(rest))
        else {
            break;
        };
        let (all, names) = (span(&found, 0, from)?, span(&found, 1, from)?);
        let forward = found.get(2).is_some();
        drop(found);
        if piece.swallowed(pattern, from, all.clone()) {
            return None;
        }
        // The subjects are task names, or this is not such a statement.
        let (subjects, subject_end) = job.listed(piece, names.start, re!(r"^\b\B"));
        if subjects.is_empty() || subject_end != names.end {
            from = names.end;
            continue;
        }
        // Several subjects share a statement only where one clearly
        // begins: after a comma they could be the tail of another list.
        let lead = piece.low().get(..all.start).unwrap_or("");
        let clear = lead.is_empty() || [": ", "; ", "; and "].iter().any(|end| lead.ends_with(end));
        if subjects.len() > 1 && !clear {
            return None;
        }
        let (objects, mut end) = job.listed(piece, all.end, opens);
        if objects.is_empty() {
            return None;
        }
        if let Some(tail) = piece.low().get(end..).and_then(|rest| done.find(rest)) {
            end += tail.end();
        }
        for subject in &subjects {
            for object in &objects {
                match forward {
                    true => job.wait(*subject, *object)?,
                    false => job.wait(*object, *subject)?,
                }
            }
        }
        piece.cross(all.start..end);
        from = end;
    }
    Some(())
}

/// What the sentences say about who does the work.
#[derive(Default)]
struct Crew {
    workers: Option<usize>,
    nouns: Vec<String>,
    /// Whether a task, once begun, is said to run without a break.
    unbroken: bool,
    /// Whether any rule about workers was stated.
    ruled: bool,
    /// Whether tasks may overlap freely.
    unlimited: bool,
    /// The sentence that gives the number of workers.
    home: Option<usize>,
}

impl Crew {
    fn noun(&mut self, found: Option<Taken>, group: usize) {
        if let Some(noun) = found.and_then(|found| found.get(group)) {
            self.nouns.push(noun.to_ascii_lowercase());
        }
        self.ruled = true;
    }

    fn read(&mut self, piece: &mut Piece) {
        // Any worker can do any task.
        while let Some(found) = piece.take(re!(
            r"\b(?:either|any|each|every) ([a-z]+) (?:can|may|is able to) (?:do|perform|handle|carry out|take|take on|work on|tackle|be given) any(?: one)?(?: of the)?(?: [a-z]+)?\b"
        )) {
            self.noun(Some(found), 1);
        }
        // One worker per task, one task per worker.
        while let Some(found) = piece.take(re!(
            r"\b(?:each|every|a|any) [a-z]+ is (?:done|carried out|performed|handled|worked on) by (?:one|a single|just one|exactly one|only one) ([a-z]+)(?: alone)?\b|\b(?:needs|requires|takes|occupies) (?:exactly |just |only )?one ([a-z]+)\b"
        )) {
            let group = if found.get(1).is_some() { 1 } else { 2 };
            self.noun(Some(found), group);
        }
        while let Some(found) = piece.take(re!(
            r"\b(?:an?|each|every|any) ([a-z]+) (?:does|can do|handles|works on|can work on|can handle|may work on|may do|can only do|can only work on|does only|works on only|only works on|only does|can do only|can work on only)(?: only| just)? (?:one|a single) [a-z]+ at (?:a|any one|any|one) time\b"
        )) {
            self.noun(Some(found), 1);
        }
        if piece.eat(re!(
            r"\b(?:only |just )?(?:one|a single) [a-z]+ at a time\b"
        )) {
            self.noun(None, 0);
        }
        // A task, once begun, runs to its end.
        let unbroken = piece.eat_all(re!(
            r"\bfrom start to finish\b|\bwithout (?:a |any )?(?:break|breaks|interruption|interruptions|stopping|pause|pauses|pausing|being interrupted|a gap|stops)\b|\b(?:carries|sees|takes|works|stays with) it (?:right )?through to (?:the |its )?(?:end|completion|finish)\b|\bthrough to the end\b|\buntil it is (?:finished|done|complete)\b|\bto completion\b|\buninterrupted\b|\bonce (?:an? )?(?:[a-z]+ )?(?:is |has been |has )?(?:begun|started),?(?: it)?\b|\b(?:cannot|can't|may not|must not) be (?:interrupted|paused|split|shared|handed over|broken off|stopped)(?: once (?:begun|started))?\b|\bin one go\b|\b(?:who |and (?:he|she|they) )?(?:cannot|can't|may not|must not|does not|do not|never) (?:stop|stops|pause|pauses|break off|leave it|switch|be interrupted)\b"
        ));
        if unbroken > 0 {
            self.unbroken = true;
            self.ruled = true;
        }
        // No limit on how much runs side by side.
        let free = piece.eat_all(re!(
            r"\b(?:(?:if|when|given that|assuming(?: that)?|provided(?: that)?|and) )?(?:any number of (?:[a-z]+ )?|as many [a-z]+ as (?:needed|you like|you wish|required|necessary|wanted|desired) |(?:the )?(?:tasks|jobs|steps|stages|activities|phases|they) )(?:may|can) (?:run|be done|be worked on|proceed|be in progress|be carried out|be under way|happen|go on|overlap|go ahead|take place)(?: freely| without limit)?\b|\bthere is no limit (?:on|to) (?:how many|the number of) [a-z]+(?: that)?(?: can| may)?(?: be)?(?: run| running| under way| in progress| done| worked on| going on| go on| overlap)?\b"
        ));
        if free > 0 {
            self.unlimited = true;
            piece.eat_all(re!(
                r"\b(?:at the same time|in parallel|simultaneously|at once|side by side|concurrently|together)\b"
            ));
        }
        while let Some(found) = piece.take(re!(r"\bthe same ([a-z]+)\b")) {
            self.noun(Some(found), 1);
        }
    }
}

/// What the question wants beyond the finish time.
#[derive(Default)]
struct Ask {
    /// How many times a least finish time was asked for.
    goals: usize,
    heads: usize,
    path: bool,
    /// Whether the length was asked for without a word such as "least".
    plain: bool,
    /// The task whose spare time is asked for, with the words that say so.
    spare: Option<(usize, String)>,
}

impl Ask {
    fn read(&mut self, piece: &mut Piece, job: &Job, units: &mut Vec<&'static str>) -> Option<()> {
        // A single task named in what is left is the one whose spare time
        // is wanted.
        let named: Vec<(usize, usize, usize)> = piece
            .words()
            .into_iter()
            .filter_map(|(at, word)| {
                let task = job.index(piece.spelt(at, word))?;
                let single = piece.mentions(&[job.names.get(task)?.clone()]);
                single.then_some((at, word.len(), task))
            })
            .collect();
        if let [(at, len, task)] = named.as_slice() {
            let (at, len, task) = (*at, *len, *task);
            let cues = re!(
                r"\b(?:take |takes |run |runs |last |lasts |be |get |go |total )?(?:longer|extra|overrun|over-run|run over|slip|slippage|delay|delayed|late|slack|float|spare|leeway|margin|postponed|stretched|lengthened|extended|overshoot)\b"
            );
            let mut words = String::new();
            while let Some(found) = piece.take(cues) {
                words.push_str(&found.get(0)?.to_ascii_lowercase());
                words.push(' ');
            }
            if words.is_empty() {
                return None;
            }
            // "without lengthening that shortest duration": the rest of the
            // sentence may only point back at the whole project.
            let low = piece.low().to_string();
            match low.find("without ") {
                Some(start) => {
                    let tail = low.get(start..)?;
                    const BACK: [&str; 24] = [
                        "without", "that", "this", "the", "least", "shortest", "minimum",
                        "overall", "total", "whole", "any", "bigger", "longer", "larger",
                        "greater", "more", "finish", "end", "all", "number", "it", "at", "later",
                        "late",
                    ];
                    // The item noun, as in "task M", may not come up again:
                    // "without delaying any other task" asks something else.
                    let item = low
                        .get(..at)
                        .and_then(|before| before.trim_end().rsplit(' ').next())
                        .filter(|noun| TASK_NOUNS.contains(noun))
                        .unwrap_or("");
                    let tailed: Vec<(usize, &str)> = piece
                        .words()
                        .into_iter()
                        .filter(|(from, _)| *from >= start)
                        .collect();
                    let harmless = tailed.iter().enumerate().all(|(index, (from, word))| {
                        let pointed = index
                            .checked_sub(1)
                            .and_then(|before| tailed.get(before))
                            .is_some_and(|(_, before)| {
                                ["the", "that", "this", "whole", "entire"].contains(before)
                            });
                        let whole = !TASK_NOUNS.contains(word)
                            || (pointed && !word.ends_with('s') && !same_noun(word, item));
                        whole
                            && job.index(piece.spelt(*from, word)).is_none()
                            && (BACK.contains(word) || !ruled(word))
                    });
                    if !harmless {
                        return None;
                    }
                    words.push_str(tail);
                    piece.cross(start..low.len());
                }
                None if re!(r"\b(?:slack|float|spare|leeway|margin)\b").is_match(&words) => {}
                None => return None,
            }
            piece.cross(at..at + len);
            piece.eat_all(re!(
                r"\bat (?:the )?(?:very )?most\b|\b(?:the )?(?:largest|greatest|maximum|most|biggest|longest)(?: possible)? (?:number of(?: extra| additional| spare)?|delay|overrun|slip|extension|amount of(?: extra| spare)? time)\b|\b(?:alone|by itself|on its own|in isolation)\b|\b(?:beyond|over|above|past|than) (?:its |the )?(?:stated|planned|given|listed|scheduled|quoted|nominal|original)(?: time| duration| length| figure)?\b|\b(?:could|can|may|might)\b"
            ));
            once(&mut self.spare, (task, words))?;
        }
        // The least time for the whole project.
        let mut goals = piece.eat_all(re!(
            r"\b(?:the )?(?:shortest|least|minimum|smallest|minimal|earliest|quickest|fastest)(?: possible)? (?:overall |total )?(?:duration|length|time|completion time|finish time|finishing time|makespan|span|completion|finish)\b"
        ));
        while let Some(found) = piece.take(re!(
            r"\b(?:the )?(?:least|smallest|minimum|fewest|lowest|minimal)(?: possible)? number of ([a-z]+)\b"
        )) {
            units.push(time_unit(&found.get(1)?.to_ascii_lowercase())?);
            goals += 1;
        }
        if piece.eat(re!(
            r"\b(?:the )?(?:length|duration)(?: in [a-z]+)? of the critical path\b"
        )) {
            self.path = true;
            goals += 1;
        }
        // "How long is the project" asks the same when nothing limits it.
        let plain = piece.take_where(
            re!(r"\b(?:the )?(?:length|duration) of (?:the|this)(?: whole| entire)? ([a-z]+)\b"),
            |found| {
                found
                    .get(1)
                    .is_some_and(|noun| !TASK_NOUNS.contains(&noun.to_ascii_lowercase().as_str()))
            },
        );
        if !plain.is_empty() {
            self.plain = true;
            goals += plain.len();
        }
        let before_soonest = goals;
        let soonest = piece.eat_all(re!(
            r"\bat (?:the )?(?:very )?(?:least|minimum|earliest|soonest|fastest|quickest)\b|\bas (?:soon|quickly|early|fast) as possible\b|\bat best\b|\b(?:the )?earliest\b"
        ));
        // "at least" beside a goal already read would belong to the spare
        // time, which is asked for at most.
        if soonest > 0 && before_soonest > 0 && self.spare.is_some() {
            return None;
        }
        while let Some(found) = piece.take(re!(r"\bhow many ([a-z]+)\b")) {
            units.push(time_unit(&found.get(1)?.to_ascii_lowercase())?);
            self.heads += 1;
            goals += usize::from(soonest > 0 && goals == 0);
        }
        let asked = piece.eat_all(re!(
            r"\b(?:how (?:long|soon|quickly)|what(?:'s| is| will be| would be)|find|determine|compute|calculate|work out|tell me)\b"
        ));
        self.heads += asked;
        if asked > 0 && soonest > 0 && goals == 0 {
            goals = 1;
        }
        self.goals += goals;
        Some(())
    }
}

pub(super) fn plan(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, SHIFTS);
    let mut job = job(&mut pieces)?;
    let total = job.names.len();
    let (mut answer, mut free) = (None, None);
    let mut crew = Crew::default();
    let mut ask = Ask::default();
    let mut units = job.units.clone();
    let mut counted: Vec<(usize, usize, Vec<String>)> = Vec::new();
    for (at, piece) in pieces.iter_mut().enumerate() {
        if let Some(found) = reply(piece, &["hours", "days", "weeks", "minutes", "months"]) {
            once(&mut answer, found)?;
            continue;
        }
        if let Some(set) = starters(piece, &job)? {
            once(&mut free, set)?;
        }
        waits(piece, &mut job)?;
        // Headings and ways of saying the work comes in tasks.
        piece.eat_all(re!(
            r"\b(?:the )?times (?:in|are)\b|\b(?:is |are |has been |was |can be )?(?:broken(?: down| up)?|split(?: up)?|divided(?: up)?) into\b|\b(?:order|ordering|precedence|sequence|sequencing) (?:constraints?|rules?|requirements?|relations?)\b"
        ));
        crew.read(piece);
        ask.read(piece, &job, &mut units)?;
        // "A task can start only when all its prerequisites are finished":
        // the general rule that the listed prerequisites spell out. It is
        // read by its vocabulary, up to the colon if there is one.
        let rule = piece.has(re!(
            r"\b(?:start|begin|begun|started|wait|commence|proceed|go ahead)\b"
        )) && piece.has(re!(r"\b(?:finished|complete|completed|done|over|ended)\b"));
        let clause = piece.low().find(':').unwrap_or(piece.low().len());
        let said: Vec<&str> = piece
            .words()
            .into_iter()
            .filter(|(from, _)| *from < clause)
            .map(|(_, word)| word)
            .collect();
        // "cannot ... until" and "can ... only when" are the two shapes.
        let barred = said
            .iter()
            .any(|word| ["cannot", "no", "wait", "waits"].contains(word));
        let waiting = said.iter().any(|word| ["until", "before"].contains(word));
        let plain = said.iter().all(|word| RULE.contains(word))
            && said.iter().skip(1).all(|word| *word != "no")
            && barred == waiting;
        if rule && plain {
            piece.cross(0..clause);
        }
        for (_, word) in piece.words() {
            if let Some(unit) = time_unit(word) {
                units.push(unit);
            }
        }
        for (value, after) in piece.counts() {
            counted.push((at, value, after));
        }
    }
    // A count is of the tasks or of the workers.
    for (at, value, after) in counted {
        if value == total {
            continue;
        }
        let noun = after.first()?;
        if crew.workers.is_some_and(|known| known != value)
            || TASK_NOUNS.contains(&noun.as_str())
            || crew.home.is_some_and(|home| home != at)
        {
            return None;
        }
        crew.workers = Some(value);
        crew.home = Some(at);
        crew.nouns.push(noun.clone());
    }
    const ALLOW: &[&str] = &[
        "whole", "all", "can", "only", "each", "every", "needed", "required", "which", "finish",
        "end", "whose",
    ];
    const CREW: &[&str] = &["only", "just", "all", "can", "may", "there", "whose"];
    for (at, piece) in pieces.iter().enumerate() {
        let allow = if crew.home == Some(at) { CREW } else { ALLOW };
        if !piece.clean(allow) || piece.mentions(&job.names) {
            return None;
        }
    }
    let unit = units.first();
    let same_kind = crew.nouns.iter().all(|noun| {
        crew.nouns
            .first()
            .is_some_and(|first| same_noun(first, noun))
    });
    if !units.iter().all(|other| Some(other) == unit) || !same_kind || ask.goals != 1 {
        return None;
    }
    if let Some(stated) = free {
        let actual = (0..total)
            .filter(|at| job.needs.get(*at) == Some(&0))
            .fold(0u32, |set, at| set | 1 << at);
        if stated != actual {
            return None;
        }
    }
    let (start, finish) = earliest(&job.lengths, &job.needs)?;
    let duration = finish.iter().copied().max()?;
    let answer = answer?;
    if let Some(workers) = crew.workers {
        // A critical path ignores how many workers there are.
        let fits =
            ask.spare.is_none() && !ask.path && !ask.plain && !crew.unlimited && ask.heads == 1;
        if !crew.ruled || workers == 0 || !fits || !matches!(answer, Reply::Digits) {
            return None;
        }
        if workers >= total {
            return Some(duration.to_string());
        }
        let least = shared(&job.lengths, &job.needs, workers)?;
        if !crew.unbroken {
            // Nothing says a task runs without a break, so the answer must
            // be one that breaks could not improve on.
            let work = job
                .lengths
                .iter()
                .try_fold(0u64, |sum, length| sum.checked_add(*length))?;
            if least != duration.max(work.div_ceil(u64::try_from(workers).ok()?)) {
                return None;
            }
        }
        return Some(least.to_string());
    }
    if crew.ruled {
        return None;
    }
    match (answer, ask.spare) {
        (Reply::Digits, None) if ask.heads == 1 => Some(duration.to_string()),
        (Reply::Keys(keys), Some((task, words))) => {
            let order = assign(
                &keys,
                [
                    &[
                        "duration",
                        "time",
                        "length",
                        "total",
                        "finish",
                        "shortest",
                        "minimum",
                        "least",
                        "makespan",
                        "completion",
                        "project",
                        "whole",
                        "overall",
                    ],
                    &[
                        "overrun",
                        "slack",
                        "float",
                        "delay",
                        "spare",
                        "margin",
                        "extra",
                        "leeway",
                        "slip",
                        "buffer",
                        "late",
                        "slippage",
                        "extension",
                        "allowance",
                    ],
                ],
                ["", &words],
            )?;
            // The spare time of a task is how late it may start without
            // pushing the finish: the finish minus the longest chain
            // through the task.
            let after = longest_after(&job.lengths, &job.needs, &start)?;
            let through = finish.get(task)?.checked_add(*after.get(task)?)?;
            let values = [duration, duration.checked_sub(through)?];
            let pairs: Vec<(&str, u64)> = keys
                .iter()
                .zip(order)
                .filter_map(|(key, part)| Some((key.as_str(), *values.get(part)?)))
                .collect();
            object(&pairs)
        }
        _ => None,
    }
}
