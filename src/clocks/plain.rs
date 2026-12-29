//! The second reader's view of a prompt: sentences from any layout, a
//! tolerant reading of the reply instruction, and the account a tool must
//! give of every token before it may answer.

use super::calendar::weekday;
use super::common::Form;
use super::lexicon::{BONDS, DETERMINERS, GRAVE, REPLY, SAFE, TALK};
use super::read::{akin, lex, risky, Kind, Line, Raw, Tok};

pub(super) struct Page {
    pub(super) lines: Vec<Line>,
    /// Whether a sentence ended in a semicolon: the next one carries on.
    pub(super) open: Vec<bool>,
    pub(super) form: Form,
    used: Vec<Vec<bool>>,
}

/// A list mark at the start of a row: a bullet or "1." or "(2)".
fn unmarked(row: &str) -> &str {
    re!(r"^(?:[-*]+|\(?\d{1,2}\)|\d{1,2}\.)\s+")
        .find(row)
        .map_or(row, |m| row.get(m.end()..).unwrap_or(row))
}

/// A story told in the past says the same as one told in the present.
fn present(word: &str) -> String {
    let now = match word {
        "was" => "is",
        "were" => "are",
        "ran" => "runs",
        "took" => "takes",
        "flew" => "flies",
        "stood" => "stands",
        "began" => "begins",
        "went" => "goes",
        "came" => "comes",
        "met" => "meets",
        "fell" => "falls",
        "lay" => "lies",
        "wrote" => "writes",
        "sat" => "sits",
        "spent" => "spends",
        "gave" => "gives",
        "waited" => "waits",
        "stayed" => "stays",
        other => other,
    };
    now.to_string()
}

/// Sentences: full stops, question marks, semicolons and line breaks close one.
fn units(task: &str) -> Option<(Vec<Line>, Vec<bool>)> {
    if task.len() > 4096 {
        return None;
    }
    let task = task
        .replace(['\u{2019}', '\u{2018}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .replace('\u{2014}', " - ")
        .replace(['\u{2013}', '\u{2022}'], "-")
        .replace('\u{2192}', "->");
    if !task.is_ascii() {
        return None;
    }
    let task = task
        .replace("e.g.", "for example")
        .replace("i.e.", "that is");
    let mut lines: Vec<Line> = Vec::new();
    let mut open: Vec<bool> = Vec::new();
    let mut close = |raw: &mut Vec<Raw>, asks: bool, semi: bool| -> Option<()> {
        if !raw.is_empty() {
            lines.push(Line {
                toks: lex(raw)?,
                asks,
            });
            open.push(semi);
            raw.clear();
        }
        (lines.len() <= 60).then_some(())
    };
    for row in task.lines() {
        let mut raw: Vec<Raw> = Vec::new();
        for chunk in unmarked(row.trim()).split_whitespace() {
            let rule = chunk.bytes().all(|b| b == b'-' || b == b'*');
            if rule || chunk == "->" || chunk == "=>" || chunk.starts_with(['(', '[']) {
                if let Some(last) = raw.last_mut() {
                    last.stop = true;
                }
            }
            if rule || chunk == "->" || chunk == "=>" {
                continue;
            }
            let body = chunk.trim_start_matches(['(', '[', '"', '\'']);
            let mut end = body.len();
            let (mut stop, mut closes, mut asks) = (false, false, false);
            while let Some(&b) = body.as_bytes().get(end.wrapping_sub(1)) {
                match b {
                    b',' | b':' | b')' | b']' => stop = true,
                    b'"' | b'\'' => {}
                    b';' | b'.' | b'!' => closes = true,
                    b'?' => (closes, asks) = (true, true),
                    _ => break,
                }
                end -= 1;
            }
            let word = body.get(..end)?;
            let lower = present(&word.to_ascii_lowercase());
            let cap = word.as_bytes().first().is_some_and(u8::is_ascii_uppercase);
            // "Monday-Friday" is a range of days.
            let range = lower
                .split_once('-')
                .filter(|(a, b)| weekday(a).is_some() && weekday(b).is_some());
            if let Some((a, b)) = range {
                for (text, stop) in [(a, false), ("to", false), (b, stop || closes)] {
                    raw.push(Raw {
                        text: text.to_string(),
                        cap: text != "to",
                        stop,
                    });
                }
            } else if !word.is_empty() {
                raw.push(Raw {
                    text: lower,
                    cap,
                    stop: stop || closes,
                });
            }
            if closes {
                close(&mut raw, asks, body.ends_with(';'))?;
            }
        }
        if let Some(last) = raw.last_mut() {
            last.stop = true;
        }
        close(&mut raw, false, false)?;
    }
    Some((lines, open))
}

/// Whether the words around a layout add only "and nothing else": "no other
/// text, please", "format only". Any other words may ask for something else.
fn bare(toks: &[Tok]) -> bool {
    let words = toks
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    re!(r"^((in |on )?(the )?(24-hour )?(local )?(format|form|notation|layout|style|shape|pattern|clock|time)|(as )?(the |a )?(full )?weekday( name| in full)?( and| then| a space| followed by)*( the| a)? (24-hour )?(local )?time( written out| in full)?|24-hour|is (fine|all (we|i) need))?( ?(only|please|exactly|alone|local time))*( ?(and|with|but))?( ?please)?( ?(write|add|give|include|say))?( ?(just that|only that|nothing (else|more|further|extra)|(no|without)( any)?( other| extra| additional| more| further)?( text| words| word| explanation| working| commentary| punctuation| than that)?|(do )?not (write |add |give |include )?(anything|any words|any text|explanation)( else)?))?( ?(only|please))*$").is_match(&words)
}

/// What a run of tokens asks of the reply: `Some(None)` when it only says
/// "nothing else", `None` when it is not an instruction at all.
fn instruction(toks: &[Tok]) -> Option<Option<Form>> {
    let (mut hm, mut ymd, mut clocks, mut days, mut isos) = (0, 0, 0, 0, 0);
    let (mut wd, mut tm, mut date, mut only) = (None, None, false, false);
    for (i, t) in toks.iter().enumerate() {
        match &t.kind {
            Kind::Clock(_) => clocks += 1,
            Kind::Day(_) => {
                // A sample weekday comes with its sample time.
                let timed = matches!(toks.get(i + 1).map(|n| &n.kind), Some(Kind::Clock(_)));
                timed.then_some(())?;
                days += 1;
            }
            Kind::Iso(_) => isos += 1,
            Kind::Span(_) if t.text == "24-hour" => {}
            // "On one line", "two digits each"; not "add one" or "one more".
            Kind::Num(_) | Kind::Ord(_) if matches!(t.text.as_str(), "one" | "two" | "first") => {
                let layout = [
                    "line", "word", "words", "space", "spaces", "sentence", "value", "answer",
                    "digits", "parts", "result", "single", "form", "format", "the", "with", "by",
                    "a",
                ];
                let next = toks.get(i + 1).map_or("", |n| n.text.as_str());
                (t.stop || next.is_empty() || layout.contains(&next)).then_some(())?;
            }
            Kind::Word => match t.text.as_str() {
                "hh:mm" => {
                    hm += 1;
                    tm = tm.or(Some(i));
                }
                "yyyy-mm-dd" => ymd += 1,
                "weekday" | "day" => wd = wd.or(Some(i)),
                "time" => tm = tm.or(Some(i)),
                "date" => date = true,
                w if REPLY.contains(&w) => {
                    let next = toks.get(i + 1).map_or("", |n| n.text.as_str());
                    let before = i
                        .checked_sub(1)
                        .and_then(|k| toks.get(k))
                        .map_or("", |n| n.text.as_str());
                    // "But not on that day", "add it": more than a layout.
                    let sane = match w {
                        "but" => !matches!(
                            next,
                            "that" | "this" | "on" | "it" | "then" | "not" | "a" | "one"
                        ),
                        "not" => {
                            !matches!(next, "on" | "that" | "this" | "it" | "for" | "in" | "by")
                        }
                        "add" | "include" => matches!(before, "not" | "or" | "nothing" | "and"),
                        "and" | "by" => i > 0 && next != "and",
                        "for" => {
                            next != "a"
                                || matches!(
                                    toks.get(i + 2).map(|n| n.text.as_str()),
                                    Some("reply" | "response" | "result")
                                )
                        }
                        "other" => {
                            matches!(before, "no" | "any" | "or" | "without" | "nothing")
                                || matches!(next, "words" | "text" | "word" | "than")
                        }
                        "back" | "more" => {
                            !next.is_empty()
                                || before == "nothing"
                                || before == "no"
                                || before == "it"
                        }
                        _ => true,
                    };
                    sane.then_some(())?;
                    only |= matches!(w, "no" | "nothing" | "only" | "not" | "without" | "just");
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    let shown = hm + ymd + clocks + days + isos > 0;
    if !shown {
        return (only && bare(toks)).then_some(None);
    }
    // "Do not use HH:MM", "HH:MM but one more": not a plain request.
    let layout = |t: &Tok| {
        !t.word() && !few(t) && t.text != "24-hour"
            || matches!(t.text.as_str(), "hh:mm" | "yyyy-mm-dd")
    };
    let last = toks.iter().rposition(layout)?;
    let first = toks.iter().position(layout)?;
    let denied = toks
        .iter()
        .take(first)
        .any(|t| matches!(t.text.as_str(), "not" | "no" | "without"));
    if denied || !bare(toks.get(last + 1..)?) {
        return None;
    }
    if (ymd == 1 || (ymd == 0 && isos == 1)) && hm + clocks + days == 0 && wd.is_none() {
        return tm.is_none().then_some(Some(Form::Date));
    }
    if ymd + isos > 0 || date || hm > 1 || clocks > 1 || days > 1 {
        return None;
    }
    if days == 0 && wd.is_none() {
        return Some(Some(Form::Clock));
    }
    // The weekday is asked for before the time, or a sample shows the order.
    let ordered = match (wd, tm) {
        (Some(day), Some(time)) => day < time,
        _ => days == 1,
    };
    ((days == 1) == (clocks == 1) && ordered).then_some(Some(Form::DayClock))
}

/// Takes the reply instruction out of the sentences and names its layout.
fn reply(lines: &mut Vec<Line>, open: &mut Vec<bool>) -> Option<Form> {
    let mut found = None;
    let mut keep = Vec::new();
    let mut flags = Vec::new();
    let was = std::mem::take(open);
    for (mut line, flag) in lines.drain(..).zip(was) {
        match instruction(&line.toks) {
            Some(None) => continue,
            Some(Some(form)) => {
                if found.replace(form).is_some() {
                    return None;
                }
                continue;
            }
            None => {}
        }
        let layout = |t: &Tok| matches!(t.text.as_str(), "hh:mm" | "yyyy-mm-dd" | "example");
        if let Some(at) = line.toks.iter().position(layout) {
            // "..., as HH:MM": the instruction is joined on to the question.
            let cut = (1..=at).find(|&c| {
                let lead = line.toks.get(c).is_some_and(|t| {
                    matches!(
                        t.text.as_str(),
                        "as" | "in" | "using" | "written" | "formatted" | "expressed" | "giving"
                    )
                });
                let edge = line.toks.get(c - 1).is_some_and(|t| t.stop);
                let tail = line.toks.get(c..).unwrap_or(&[]);
                (lead || edge) && matches!(instruction(tail), Some(Some(_)))
            })?;
            let form = instruction(line.toks.get(cut..)?)??;
            if found.replace(form).is_some() {
                return None;
            }
            line.toks.truncate(cut);
            while line.toks.last().is_some_and(|t| {
                matches!(
                    t.text.as_str(),
                    "and" | "then" | "please" | "write" | "it" | "give" | "express"
                )
            }) {
                line.toks.pop();
            }
            if let Some(last) = line.toks.last_mut() {
                last.stop = true;
            }
        }
        if !line.toks.is_empty() {
            keep.push(line);
            flags.push(flag);
        }
    }
    *lines = keep;
    *open = flags;
    found
}

/// Deeds that change the facts of a story when done to something.
pub(super) const ALTERING: &[&str] = &[
    "doubled",
    "halved",
    "skipped",
    "ignored",
    "excluded",
    "reversed",
    "delayed",
    "postponed",
    "shortened",
    "extended",
    "moved",
    "cancelled",
    "canceled",
    "swapped",
    "replaced",
    "reduced",
    "increased",
    "changed",
    "added",
    "removed",
    "dropped",
    "missed",
    "suspended",
    "interrupted",
    "repeated",
    "advanced",
    "retarded",
    "adjusted",
    "altered",
    "shifted",
    "stopped",
    "closed",
    "opened",
    "started",
    "resumed",
    "paused",
    "halted",
    "blocked",
    "diverted",
    "rerouted",
    "included",
    "counted",
    "discounted",
    "waived",
    "lifted",
    "restored",
    "brought",
    "pushed",
    "rounded",
    "truncated",
    "tripled",
    "quartered",
    "slowed",
    "speeded",
    "accelerated",
];

/// Words that open a sentence telling the reader to change the problem.
const BIDDING: &[&str] = &[
    "ignore",
    "disregard",
    "omit",
    "exclude",
    "forget",
    "neglect",
    "drop",
    "remove",
    "change",
    "replace",
    "swap",
    "skip",
    "double",
    "halve",
    "treat",
    "pretend",
    "consider",
    "take",
];

/// What a tool lets pass among the words it did not read.
pub(super) struct Leave<'a> {
    /// The family's own harmless words.
    pub(super) words: &'a [&'a str],
    /// Whether a capitalised name the tool did not use may stand.
    pub(super) strangers: bool,
    /// Words of the sentences that define the job; their kin are harmless.
    pub(super) kin: &'a [String],
    /// Whether a word said twice in different forms is a topic, not a rule.
    pub(super) echo: bool,
    /// Whether, once the first clock time has been given, every word must
    /// be a known one: for stories where a stray verb can undo an event.
    pub(super) strict: bool,
    /// Words that are harmless only before the first clock time is given.
    pub(super) early: &'a [&'a str],
}

impl Page {
    pub(super) fn read(task: &str) -> Option<Page> {
        let (mut lines, mut open) = units(task)?;
        let form = reply(&mut lines, &mut open)?;
        open.resize(lines.len(), false);
        let inquiring = |l: &Line| {
            let asking = [
                "what", "when", "which", "how", "where", "what's", "when's", "who", "why", "whose",
            ];
            l.asks && (l.has_any(&asking) || l.toks.iter().any(|t| !t.word()))
        };
        let asked = lines.iter().any(inquiring);
        for line in &mut lines {
            // "Can anyone check my sums?" asks for nothing that has an answer.
            line.asks = inquiring(line);
            for i in 0..line.toks.len() {
                // "He had a boat", "she had to go": told, not supposed.
                let holding = matches!(
                    line.text(i + 1),
                    "a" | "an"
                        | "the"
                        | "two"
                        | "to"
                        | "his"
                        | "her"
                        | "their"
                        | "its"
                        | "no"
                        | "three"
                );
                let inverted = i == 0
                    || line.toks.get(i - 1).is_some_and(|t| t.stop)
                    || matches!(line.before(i), "and" | "but" | "or" | "if");
                if holding && !inverted && line.text(i) == "had" {
                    line.toks.get_mut(i)?.text = "has".to_string();
                }
            }
            // "I'd like to know when ...": a question without its mark.
            let wish = (0..line.toks.len()).any(|i| {
                matches!(line.text(i), "like" | "want" | "need" | "wish")
                    && line.text(i + 1) == "to"
                    && line.text(i + 2) == "know"
            });
            line.asks |= (wish && !asked) || (line.text(0) == "tell" && line.text(1) == "me");
        }
        // "State the time at which ...", "Required: the date of ...".
        if !lines.iter().any(|l| l.asks) {
            let orders = |l: &Line| {
                let bids = [
                    "state",
                    "determine",
                    "required",
                    "find",
                    "calculate",
                    "give",
                    "compute",
                    "report",
                    "wanted",
                ];
                let sought = [
                    "time", "date", "day", "reading", "what", "when", "arrival", "weekday",
                ];
                bids.contains(&l.text(0)) && l.has_any(&sought) && l.clocks() + l.spans() == 0
            };
            if let Some(line) = lines.iter_mut().rev().find(|l| orders(l)) {
                line.asks = true;
            }
        }
        let used = lines.iter().map(|l| vec![false; l.toks.len()]).collect();
        let mut page = Page {
            lines,
            open,
            form,
            used,
        };
        page.phrases(&[
            "as soon as",
            "i looked it up",
            "i've looked it up",
            "i checked",
            "i've checked",
        ]);
        page.preface();
        page.reasons();
        Some(page)
    }

    pub(super) fn tok(&self, line: usize, at: usize) -> Option<&Tok> {
        self.lines.get(line)?.toks.get(at)
    }

    pub(super) fn text(&self, line: usize, at: usize) -> &str {
        self.tok(line, at).map_or("", |t| t.text.as_str())
    }

    /// Marks tokens as read by the tool.
    pub(super) fn mark(&mut self, line: usize, at: usize, len: usize) {
        if let Some(row) = self.used.get_mut(line) {
            for slot in row.iter_mut().skip(at).take(len) {
                *slot = true;
            }
        }
    }

    pub(super) fn marked(&self, line: usize, at: usize) -> bool {
        self.used
            .get(line)
            .and_then(|row| row.get(at))
            .copied()
            .unwrap_or(true)
    }

    /// Marks every place where the words of a phrase stand in a row.
    pub(super) fn phrase(&mut self, words: &[&str]) -> bool {
        let mut hit = false;
        for l in 0..self.lines.len() {
            let n = self.lines.get(l).map_or(0, |x| x.toks.len());
            for i in 0..n {
                let fits = words
                    .iter()
                    .enumerate()
                    .all(|(k, w)| self.text(l, i + k) == *w && !self.marked(l, i + k));
                if fits {
                    self.mark(l, i, words.len());
                    hit = true;
                }
            }
        }
        hit
    }

    /// Marks each phrase of a table wherever it stands, longest first.
    pub(super) fn phrases(&mut self, table: &[&str]) {
        let mut all: Vec<Vec<&str>> = table.iter().map(|p| p.split(' ').collect()).collect();
        all.sort_by_key(|p| std::cmp::Reverse(p.len()));
        for words in all {
            self.phrase(&words);
        }
    }

    /// Marks words for the day a story is set on, for answers that are a
    /// clock time alone.
    pub(super) fn someday(&mut self) {
        // "One Tuesday": the only weekday of a story told in clock times.
        let days = || {
            self.lines
                .iter()
                .flat_map(|l| &l.toks)
                .filter(|t| matches!(t.kind, Kind::Day(_)))
        };
        if days().count() == 1 && days().all(|t| !t.text.ends_with("ys")) {
            for l in 0..self.lines.len() {
                for i in 1..self.lines.get(l).map_or(0, |x| x.toks.len()) {
                    let led = matches!(
                        self.text(l, i - 1),
                        "one" | "on" | "that" | "a" | "last" | "this"
                    );
                    if led && matches!(self.tok(l, i).map(|t| &t.kind), Some(Kind::Day(_))) {
                        let past = usize::from(self.text(l, i - 1) == "last");
                        self.mark(l, i - past, 1 + past);
                    }
                }
            }
        }
        self.phrases(&[
            "of course",
            "i am",
            "today",
            "tomorrow",
            "yesterday",
            "tonight",
            "this morning",
            "this afternoon",
            "this evening",
            "later that day",
            "later that morning",
            "later that afternoon",
            "later that evening",
            "later that night",
            "that day",
            "that morning",
            "that evening",
            "that night",
            "that afternoon",
            "one morning",
            "one afternoon",
            "one evening",
        ]);
    }

    /// Marks why something is done at a time: "opens the tap at 10:35 to
    /// water the beans". Words the tool itself reads (`clash`) stay unread.
    pub(super) fn purposes(&mut self, clash: &[&str]) {
        for l in 0..self.lines.len() {
            for i in 1..self.lines.get(l).map_or(0, |x| x.toks.len()) {
                let timed = matches!(
                    self.tok(l, i - 1).map(|t| &t.kind),
                    Some(Kind::Clock(_) | Kind::Span(_))
                );
                if !timed || self.text(l, i) != "to" {
                    continue;
                }
                let (_, stop) = self.clause(l, i);
                let joint = |k: &usize| BONDS.contains(&self.text(l, *k));
                let end = (i + 1..stop).find(joint).unwrap_or(stop);
                let deed = self.text(l, i + 1);
                let object = self.text(l, i + 2);
                let done = (!SAFE.contains(&deed)
                    || matches!(deed, "answer" | "take" | "get" | "make" | "see" | "call"))
                    && (matches!(
                        object,
                        "the"
                            | "a"
                            | "an"
                            | "his"
                            | "her"
                            | "their"
                            | "its"
                            | "my"
                            | "our"
                            | "some"
                    ) || object.ends_with('s'));
                let plain = (i + 1..end).all(|k| {
                    self.tok(l, k).is_some_and(|t| {
                        t.word() && !t.cap && !risky(&t.text) && !clash.contains(&t.text.as_str())
                    })
                });
                if done && plain && end > i + 2 && end - i <= 7 {
                    self.mark(l, i, end - i);
                }
            }
        }
    }

    /// Marks a reason that tells no figure, no name and no doubtful word:
    /// "..., because it only trickles". A reason that tells how a thing
    /// stands ("because it was open") is part of the story.
    fn reasons(&mut self) {
        let states = [
            "open", "opened", "closed", "shut", "off", "on", "running", "running", "back", "away",
            "out",
        ];
        for l in 0..self.lines.len() {
            for i in 1..self.lines.get(l).map_or(0, |x| x.toks.len()) {
                let (_, to) = self.clause(l, i);
                let plain = (i + 1..to).all(|k| {
                    self.tok(l, k).is_some_and(|t| {
                        t.word()
                            && !t.proper()
                            && !risky(&t.text)
                            && !states.contains(&t.text.as_str())
                    })
                });
                if self.text(l, i) == "because" && plain && to > i + 1 {
                    self.mark(l, i, to - i);
                }
            }
        }
    }

    /// Marks the number in a label such as "Flight 2" or "Leg 1".
    pub(super) fn labels(&mut self, nouns: &[&str]) {
        for l in 0..self.lines.len() {
            for i in 1..self.lines.get(l).map_or(0, |x| x.toks.len()) {
                let whole = match self.tok(l, i).map(|t| &t.kind) {
                    Some(Kind::Num(q)) => q.whole().is_some_and(|n| (1..=20).contains(&n)),
                    _ => false,
                };
                let digits = self.text(l, i).bytes().all(|b| b.is_ascii_digit());
                if whole && digits && nouns.contains(&self.text(l, i - 1)) {
                    self.mark(l, i, 1);
                }
            }
        }
    }

    /// Marks "the following" where it only announces what comes next.
    pub(super) fn preface(&mut self) {
        for l in 0..self.lines.len() {
            let n = self.lines.get(l).map_or(0, |x| x.toks.len());
            for i in 1..n {
                let last = i + 1 == n || self.tok(l, i).is_some_and(|t| t.stop);
                if self.text(l, i) == "following" && self.text(l, i - 1) == "the" && last {
                    self.mark(l, i, 1);
                }
            }
        }
    }

    /// Marks counts of things ("three airports") that agree with the model.
    pub(super) fn counts(&mut self, allowed: &[i128]) {
        for l in 0..self.lines.len() {
            for i in 0..self.lines.get(l).map_or(0, |x| x.toks.len()) {
                let count = match self.tok(l, i).map(|t| &t.kind) {
                    Some(Kind::Num(q)) => q.whole(),
                    _ => None,
                };
                let noun = self
                    .tok(l, i + 1)
                    .is_some_and(|t| t.word() && !risky(&t.text));
                if noun && count.is_some_and(|c| allowed.contains(&c)) {
                    self.mark(l, i, 1);
                }
            }
        }
    }

    /// The clause around a token: the stretch between two pauses.
    pub(super) fn clause(&self, line: usize, at: usize) -> (usize, usize) {
        let Some(row) = self.lines.get(line) else {
            return (0, 0);
        };
        let stop = |i: usize| row.toks.get(i).is_none_or(|t| t.stop);
        let mut from = at.min(row.toks.len());
        while from > 0 && !stop(from - 1) {
            from -= 1;
        }
        let mut to = at;
        while to < row.toks.len() && !stop(to) {
            to += 1;
        }
        (from, (to + 1).min(row.toks.len()))
    }

    /// Whether another word of the prompt shares the stem of this one.
    fn echoed(&self, line: usize, at: usize) -> bool {
        let text = self.text(line, at);
        let twin = |other: &str| {
            let same = text
                .bytes()
                .zip(other.bytes())
                .take_while(|(a, b)| a == b)
                .count();
            same >= 4 && same + 3 >= text.len().min(other.len())
        };
        self.lines.iter().enumerate().any(|(l, row)| {
            row.toks
                .iter()
                .enumerate()
                .any(|(i, t)| (l, i) != (line, at) && t.word() && twin(&t.text))
        })
    }

    /// Whether every token the tool did not read is harmless where it stands.
    pub(super) fn settled(&self, leave: &Leave) -> bool {
        let timed = |row: &Line| row.toks.iter().any(|t| matches!(t.kind, Kind::Clock(_)));
        let begun = self.lines.iter().position(timed).unwrap_or(usize::MAX);
        // Sentences before the first figure only set the scene.
        let begins = self
            .lines
            .iter()
            .position(|l| l.asks || l.toks.iter().any(|t| !t.word() && !few(t)));
        let begins = begins.unwrap_or(0);
        for (l, line) in self.lines.iter().enumerate() {
            let strict = leave.strict && l >= begun;
            let mut noun = vec![false; line.toks.len()];
            for (i, t) in line.toks.iter().enumerate() {
                if self.marked(l, i) {
                    // "The ferry dock": a thing the tool knows can open a name.
                    let lead = i.checked_sub(1).is_some_and(|k| {
                        DETERMINERS.contains(&line.text(k)) || noun.get(k) == Some(&true)
                    });
                    if let Some(slot) = noun.get_mut(i).filter(|_| lead && t.word() && !t.stop) {
                        *slot = true;
                    }
                    continue;
                }
                let text = t.text.as_str();
                if !t.word() {
                    // "one" and "first" are as often words as numbers.
                    if matches!(text, "one" | "first") {
                        continue;
                    }
                    return false;
                }
                let next = line.toks.get(i + 1);
                let topic = [
                    "reading",
                    "read",
                    "thinking",
                    "asking",
                    "talking",
                    "wondering",
                    "heard",
                    "puzzle",
                    "question",
                    "problem",
                    "one",
                    "story",
                    "something",
                    "curious",
                ];
                let told = i
                    .checked_sub(1)
                    .is_some_and(|k| topic.contains(&line.text(k)));
                let starts = i == 0 || line.toks.get(i - 1).is_some_and(|t| t.stop);
                let scenic = l < begins && !GRAVE.contains(&text) && !BIDDING.contains(&text);
                let pardoned = scenic
                    || matches!(text, "assume" | "assuming")
                    || (text == "later" && i == 0 && t.stop)
                    || (text == "last" && next.is_some_and(|x| matches!(x.kind, Kind::Span(_))))
                    || (text == "expected" && line.asks)
                    || (text == "scheduled" && matches!(line.before(i), "is" | "are" | "be"))
                    || (text == "miss" && t.cap && next.is_some_and(|x| x.cap))
                    || (starts
                        && matches!(
                            text,
                            "suppose" | "supposing" | "imagine" | "picture" | "consider"
                        ))
                    || (text == "about" && (next.is_some_and(Tok::word) || told));
                if (risky(text) && !pardoned)
                    || matches!(
                        text,
                        "hh:mm" | "yyyy-mm-dd" | "example" | "former" | "latter"
                    )
                {
                    return false;
                }
                // A noun phrase runs on from its opening word: "my local repair shop".
                let before = i.checked_sub(1).and_then(|k| line.toks.get(k));
                let opened = before.is_some_and(|b| {
                    DETERMINERS.contains(&b.text.as_str())
                        || b.text.ends_with("'s")
                        || matches!(b.kind, Kind::Num(_) | Kind::Ord(_))
                });
                let chained = i.checked_sub(1).and_then(|k| noun.get(k)) == Some(&true);
                let named = (opened || chained) && !DETERMINERS.contains(&text);
                if pardoned
                    || SAFE.contains(&text)
                    || TALK.contains(&text)
                    || leave.words.contains(&text)
                    || (!strict && leave.early.contains(&text))
                {
                    if let Some(slot) = noun.get_mut(i).filter(|_| named) {
                        *slot = true;
                    }
                    continue;
                }
                if leave.kin.iter().any(|k| akin(k, text) || rooted(k, text))
                    || (leave.echo && self.echoed(l, i))
                {
                    continue;
                }
                // "In the clockmaker's window": an owner is only ever a name.
                if text.ends_with("'s") && opened {
                    continue;
                }
                // A name may open a sentence: "Lena flies ...".
                let opens = i == 0
                    && t.cap
                    && !text.ends_with("ing")
                    && !text.ends_with("ed")
                    && !BIDDING.contains(&text)
                    && next.is_some_and(|x| x.word() && !DETERMINERS.contains(&x.text.as_str()));
                // "Timeline: ...": a heading before its colon.
                let heading =
                    i == 0 && t.stop && t.cap && !text.ends_with("ed") && !text.ends_with("ing");
                if strict && !heading {
                    return false;
                }
                if heading {
                    continue;
                }
                if t.proper() || (opens && leave.strangers) {
                    if leave.strangers {
                        continue;
                    }
                    return false;
                }
                // A sentence that touches nothing of the problem may say anything.
                let (from, to) = self.clause(l, i);
                let idle = (from..to).all(|k| {
                    let tok = line.toks.get(k);
                    !self.marked(l, k)
                        && tok.is_some_and(|x| x.word() || x.text == "one")
                        && !tok.is_some_and(|x| {
                            matches!(
                                x.text.as_str(),
                                "it" | "they"
                                    | "he"
                                    | "she"
                                    | "them"
                                    | "its"
                                    | "their"
                                    | "both"
                                    | "each"
                                    | "all"
                            )
                        })
                });
                if idle {
                    continue;
                }
                // The opening sentence sets the scene in words of its own.
                if l == 0 {
                    continue;
                }
                // "Is lodged", "is heard": something is done, nothing is changed,
                // unless the deed is one that alters the story.
                let passive = before.is_some_and(|b| {
                    matches!(
                        b.text.as_str(),
                        "is" | "are" | "was" | "were" | "be" | "been"
                    )
                });
                if passive && text.ends_with("ed") && !ALTERING.contains(&text) {
                    continue;
                }
                // Otherwise an unknown word must sit where only a name can.
                let label = i == 0 && (t.stop || text.ends_with('s'));
                // "feed" and "seed" are things; other "-ed" words may be deeds.
                let thing = text.ends_with("eed") && !matches!(text, "freed" | "agreed");
                let thing = thing || text.len() <= 3;
                let shaped = (!text.ends_with("ed") || thing) && !text.ends_with("ly");
                if shaped && (opened || chained || label) && text.len() > 1 {
                    if let Some(slot) = noun.get_mut(i) {
                        *slot = true;
                    }
                    continue;
                }
                return false;
            }
        }
        true
    }
}

/// "Calibrate" and "calibration": long words with one long beginning.
fn rooted(a: &str, b: &str) -> bool {
    a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count() >= 7
}

/// "Two trains": a count that sets the scene rather than tells the story.
pub(super) fn few(tok: &Tok) -> bool {
    let small = matches!(&tok.kind, Kind::Num(q) if q.whole().is_some_and(|n| n <= 6));
    (small && tok.text.bytes().all(|b| b.is_ascii_alphabetic())) || tok.text == "first"
}

/// Things known by the words of their names: devices, dials, vehicles.
pub(super) struct Roster {
    pub(super) names: Vec<Vec<String>>,
}

pub(super) fn single(word: &str) -> &str {
    let word = word.strip_suffix("'s").unwrap_or(word);
    if word.len() > 3 && !word.ends_with("ss") {
        word.strip_suffix('s').unwrap_or(word)
    } else {
        word
    }
}

/// The proper names of a story, without words such as "I" that are
/// capitals for another reason.
pub(super) fn proper_names(lines: &[Line]) -> Vec<Vec<String>> {
    let mut all = super::read::names(lines, None);
    all.retain(|name| {
        !matches!(name.as_slice(), [one] if SAFE.contains(&one.as_str()) || one.starts_with("i'"))
    });
    all
}

/// The proper names that stand where a place does at least once: after a
/// word such as "from" or "at", or before "to" or "station". The others
/// are people.
pub(super) fn place_names(lines: &[Line]) -> Vec<Vec<String>> {
    let leads = [
        "from", "to", "at", "in", "into", "via", "for", "towards", "toward", "reach", "reaches",
        "leaving", "of", "through", "and", "then", "depart", "departs", "leave", "leaves",
        "between",
    ];
    let trails = [
        "to", "station", "stop", "terminal", "airport", "time", "harbour", "pier", "quay",
    ];
    let mut all = proper_names(lines);
    all.retain(|name| {
        lines.iter().any(|line| {
            (0..line.toks.len()).any(|i| {
                let fits = name.iter().enumerate().all(|(k, w)| line.text(i + k) == w);
                let arrow = i > 0
                    && line
                        .toks
                        .get(i - 1)
                        .is_some_and(|t| t.stop && !t.text.ends_with(','));
                let after = line.text(i + name.len());
                let led = leads.contains(&line.before(i))
                    || (line.before(i) == "the"
                        && i > 1
                        && matches!(line.text(i - 2), "to" | "from"));
                fits && (led || trails.contains(&after) || (arrow && i > 1))
            })
        })
    });
    all
}

/// A noun without its plural ending: "ferries", "buses", "trams".
pub(super) fn singular(word: &str) -> String {
    let cut = |end: &str, put: &str| word.strip_suffix(end).map(|stem| format!("{stem}{put}"));
    if word.len() <= 3 || word.ends_with("ss") || word.ends_with("us") || word.ends_with("is") {
        return word.to_string();
    }
    cut("ies", "y")
        .or_else(|| {
            ["ses", "xes", "ches", "shes"]
                .iter()
                .find_map(|e| cut(e, e.get(..e.len() - 2).unwrap_or("")))
        })
        .or_else(|| cut("s", ""))
        .unwrap_or_else(|| word.to_string())
}

impl Roster {
    /// The things a mention starting at a token may mean, and its length.
    /// A lone label ("B", "2") names a thing only when written as one.
    pub(super) fn mention(&self, line: &Line, at: usize) -> Option<(Vec<usize>, usize)> {
        let mut found: Vec<usize> = (0..self.names.len()).collect();
        let mut len = 0;
        while let Some(tok) = line.toks.get(at + len) {
            let word = single(&tok.text);
            let label = word.len() == 1 || word.bytes().all(|b| b.is_ascii_digit());
            if label && len == 0 && !(tok.cap && tok.word()) {
                break;
            }
            // "A farmer ..." opens with an article; "A is opened" names a thing.
            let follows = [
                "is", "was", "alone", "and", "or", "gains", "loses", "has", "will", "would",
                "runs", "stays", "remains", "opens", "closes", "starts", "stops", "shows", "reads",
                "can", "could", "takes",
            ];
            let article = word == "a" && at == 0 && len == 0;
            if article && !tok.stop && !follows.contains(&line.text(at + 1)) {
                break;
            }
            let next: Vec<usize> = found
                .iter()
                .copied()
                .filter(|i| {
                    self.names.get(*i).is_some_and(|name| {
                        name.iter().any(|w| {
                            w == word || *w == tok.text || w.strip_suffix("'s") == Some(word)
                        })
                    })
                })
                .collect();
            if next.is_empty() {
                // "The green one": a thing called by its first word alone.
                if len > 0 && word == "one" {
                    len += 1;
                }
                break;
            }
            found = next;
            len += 1;
        }
        (len > 0).then_some((found, len))
    }
}
