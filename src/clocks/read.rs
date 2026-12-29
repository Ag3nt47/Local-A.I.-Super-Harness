//! Turns a prompt into sentences of tokens (words, clock times, lengths of
//! time, numbers, distances, speeds, weekdays, months). A tool then labels the
//! tokens that play a part in its problem and checks that nothing else in the
//! sentence could change the meaning.

use super::calendar::{date, month, weekday};
use super::common::{clock, count, ordinal, quantity, Q};
use super::layout::{form, leads, Form};
pub(super) use super::scan::{akin, grounded, named, names, scan, timed, Found, Item, Scan, Val};
pub(super) use super::words::{risky, EVERYDAY};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Word,
    /// Minutes after midnight.
    Clock(i128),
    /// A length of time in minutes.
    Span(Q),
    Num(Q),
    Ord(i128),
    /// Monday is 0.
    Day(i128),
    Month(i128),
    /// A distance, and whether it is metric.
    Dist(Q, bool),
    /// Distance per minute, and whether it is metric.
    Speed(Q, bool),
    /// A full date written with digits, as a day number.
    Iso(i128),
    /// Minutes past each hour.
    Past(Vec<i128>),
}

#[derive(Clone, Debug)]
pub(super) struct Tok {
    pub(super) text: String,
    pub(super) kind: Kind,
    /// Written with a capital letter.
    pub(super) cap: bool,
    /// The first word of its sentence.
    pub(super) first: bool,
    /// A comma, colon, dash or bracket follows.
    pub(super) stop: bool,
}

impl Tok {
    pub(super) fn word(&self) -> bool {
        self.kind == Kind::Word
    }

    /// A capital that is not just the start of a sentence.
    pub(super) fn proper(&self) -> bool {
        self.cap && !self.first
    }
}

pub(super) struct Line {
    pub(super) toks: Vec<Tok>,
    /// The sentence ends with a question mark.
    pub(super) asks: bool,
}

impl Line {
    /// The text of a token, or nothing past either end.
    pub(super) fn text(&self, at: usize) -> &str {
        self.toks.get(at).map_or("", |t| t.text.as_str())
    }

    pub(super) fn before(&self, at: usize) -> &str {
        at.checked_sub(1).map_or("", |i| self.text(i))
    }

    pub(super) fn has(&self, word: &str) -> bool {
        self.toks.iter().any(|t| t.text == word)
    }

    pub(super) fn has_any(&self, words: &[&str]) -> bool {
        self.toks.iter().any(|t| words.contains(&t.text.as_str()))
    }

    pub(super) fn clocks(&self) -> usize {
        let timed = |t: &&Tok| matches!(t.kind, Kind::Clock(_));
        self.toks.iter().filter(timed).count()
    }

    pub(super) fn spans(&self) -> usize {
        let long = |t: &&Tok| matches!(t.kind, Kind::Span(_));
        self.toks.iter().filter(long).count()
    }
}

pub(super) struct Problem {
    pub(super) lines: Vec<Line>,
    pub(super) form: Form,
}

pub(super) struct Raw {
    pub(super) text: String,
    pub(super) cap: bool,
    pub(super) stop: bool,
}

const HOURS: [&str; 5] = ["hours", "hour", "hrs", "hr", "h"];
const MINUTES: [&str; 4] = ["minutes", "minute", "mins", "min"];
const SECONDS: [&str; 4] = ["seconds", "second", "secs", "sec"];
const DAYS: [&str; 2] = ["days", "day"];
const KM: [&str; 6] = [
    "km",
    "kms",
    "kilometres",
    "kilometers",
    "kilometre",
    "kilometer",
];
const MILES: [&str; 2] = ["miles", "mile"];
const KMH: [&str; 5] = ["km/h", "kph", "kmh", "km/hr", "kmph"];
const MPH: [&str; 2] = ["mph", "mi/h"];

/// Minutes in one of a unit of time.
fn unit(word: &str) -> Option<Q> {
    if HOURS.contains(&word) {
        Q::int(60)
    } else if MINUTES.contains(&word) {
        Q::int(1)
    } else if SECONDS.contains(&word) {
        Q::new(1, 60)
    } else if DAYS.contains(&word) {
        Q::int(1440)
    } else {
        None
    }
}

struct Lexer<'a> {
    raw: &'a [Raw],
    at: usize,
}

impl Lexer<'_> {
    fn text(&self, at: usize) -> &str {
        self.raw.get(at).map_or("", |r| r.text.as_str())
    }

    fn stop(&self, at: usize) -> bool {
        self.raw.get(at).is_some_and(|r| r.stop)
    }

    /// "10, 25 and 40 minutes past every hour" from its first number.
    fn past(&self) -> Option<(Kind, usize)> {
        let small = |s: &str| count(s).filter(|m| *m < 60);
        let mut minutes = vec![small(self.text(self.at))?];
        let mut j = self.at + 1;
        loop {
            let listed = self.stop(j - 1) || self.text(j) == "and";
            let next = if self.text(j) == "and" { j + 1 } else { j };
            match small(self.text(next)).filter(|_| listed) {
                Some(m) if !minutes.contains(&m) && minutes.len() < 12 => {
                    minutes.push(m);
                    j = next + 1;
                }
                _ => break,
            }
        }
        if MINUTES.contains(&self.text(j)) {
            j += 1;
        }
        let each = matches!(self.text(j + 1), "every" | "each" | "the");
        (self.text(j) == "past" && each && self.text(j + 2) == "hour")
            .then_some((Kind::Past(minutes), j + 3 - self.at))
    }

    /// A number with the unit that follows it, if any.
    fn measure(&self) -> Option<(Kind, usize)> {
        let word = self.text(self.at);
        // "20-minute" and "285-km" carry their unit after a hyphen.
        if let Some((n, u)) = word.rsplit_once('-') {
            if let (Some(n), Some(per)) = (quantity(n), unit(u)) {
                return Some((Kind::Span(n.times(per)?), 1));
            }
            if let Some(n) = quantity(n).filter(|_| KM.contains(&u) || MILES.contains(&u)) {
                return Some((Kind::Dist(n, KM.contains(&u)), 1));
            }
        }
        let n = quantity(word)?;
        let next = self.text(self.at + 1);
        let joined = self.raw.get(self.at).is_some_and(|r| !r.stop);
        if !joined {
            return Some((Kind::Num(n), 1));
        }
        let hourly = |d: Q| d.over(Q::int(60)?);
        if KMH.contains(&next) || MPH.contains(&next) {
            return Some((Kind::Speed(hourly(n)?, KMH.contains(&next)), 2));
        }
        if KM.contains(&next) || MILES.contains(&next) {
            let metric = KM.contains(&next);
            let per = matches!(self.text(self.at + 2), "per" | "an" | "a" | "each");
            if per && self.text(self.at + 3) == "hour" && !self.stop(self.at + 1) {
                return Some((Kind::Speed(hourly(n)?, metric), 4));
            }
            return Some((Kind::Dist(n, metric), 2));
        }
        if let Some(per) = unit(next) {
            let mut total = n.times(per)?;
            let mut len = 2;
            if HOURS.contains(&next) && !self.stop(self.at + 1) {
                let skip = usize::from(self.text(self.at + 2) == "and");
                let m = self.at + 2 + skip;
                let minutes = count(self.text(m)).filter(|v| *v < 60);
                if let Some(v) = minutes.filter(|_| MINUTES.contains(&self.text(m + 1))) {
                    total = total.plus(Q::int(v)?)?;
                    len = m + 2 - self.at;
                } else if skip == 1 && self.text(m) == "a" && self.text(m + 1) == "half" {
                    total = total.plus(Q::int(30)?)?;
                    len = m + 2 - self.at;
                }
            }
            return Some((Kind::Span(total), len));
        }
        // "2 and a half hours".
        if next == "and" && self.text(self.at + 2) == "a" && self.text(self.at + 3) == "half" {
            if let Some(per) = unit(self.text(self.at + 4)) {
                let total = n.plus(Q::new(1, 2)?)?.times(per)?;
                return Some((Kind::Span(total), 5));
            }
        }
        Some((Kind::Num(n), 1))
    }

    /// Fixed wordings of a length of time or a minute of the hour.
    fn idiom(&self) -> Option<(Kind, usize)> {
        let words: Vec<&str> = (0..5).map(|k| self.text(self.at + k)).collect();
        let each = |w: &str| matches!(w, "every" | "each" | "the");
        let span = |minutes: i128, len: usize| Some((Kind::Span(Q::int(minutes)?), len));
        match words.as_slice() {
            ["on", "the", "hour", ..] => Some((Kind::Past(vec![0]), 3)),
            ["half", "past", w, "hour", ..] if each(w) => Some((Kind::Past(vec![30]), 4)),
            ["half", "an", "hour", ..] => span(30, 3),
            ["an", "hour", "and", "a", "half"] => span(90, 5),
            ["a", "quarter", "of", "an", "hour"] => span(15, 5),
            ["an", "hour", ..] => span(60, 2),
            _ => None,
        }
    }

    fn next(&mut self) -> Option<(Kind, usize)> {
        let word = self.text(self.at);
        let after = self.text(self.at + 1);
        if word.contains(':') {
            if let Some(minutes) = clock(word) {
                return Some((Kind::Clock(minutes), 1));
            }
        }
        if word.len() == 10 && word.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            if let Some(day) = date(word) {
                return Some((Kind::Iso(day), 1));
            }
        }
        // "24-hour time" names a notation, not a length of time.
        let notation = matches!(
            after,
            "time" | "clock" | "format" | "notation" | "hh:mm" | "style" | "form" | "times"
        );
        if (word == "24-hour" || word == "12-hour") && notation {
            return Some((Kind::Word, 1));
        }
        // "one" is often a pronoun.
        let pronoun = word == "one" && matches!(after, "another" | "of");
        if pronoun
            || (word == "one"
                && matches!(
                    self.text(self.at.wrapping_sub(1)),
                    "no" | "each" | "which" | "any"
                ))
        {
            return Some((Kind::Word, 1));
        }
        if let Some(found) = self.idiom() {
            return Some(found);
        }
        let starts_number = word.as_bytes().first().is_some_and(u8::is_ascii_digit)
            || count(word.split('-').next().unwrap_or("")).is_some()
            || count(word).is_some();
        if starts_number {
            if let Some(found) = self.past().or_else(|| self.measure()) {
                return Some(found);
            }
        }
        if let Some(n) = ordinal(word) {
            return Some((Kind::Ord(n), 1));
        }
        let single = word.strip_suffix('s').unwrap_or(word);
        if let Some(day) = weekday(single) {
            return Some((Kind::Day(day), 1));
        }
        let raw = self.raw.get(self.at)?;
        let dated = count(after).is_some()
            || ordinal(after).is_some()
            || count(self.text(self.at.wrapping_sub(1))).is_some()
            || ordinal(self.text(self.at.wrapping_sub(1))).is_some();
        if let Some(m) = month(word).filter(|_| raw.cap || dated) {
            return Some((Kind::Month(m), 1));
        }
        Some((Kind::Word, 1))
    }
}

pub(super) fn lex(raw: &[Raw]) -> Option<Vec<Tok>> {
    let mut lexer = Lexer { raw, at: 0 };
    let mut toks = Vec::new();
    while lexer.at < raw.len() {
        let (kind, len) = lexer.next()?;
        let end = lexer.at + len.max(1);
        let words: Vec<&str> = (lexer.at..end).map(|i| lexer.text(i)).collect();
        let head = raw.get(lexer.at)?;
        toks.push(Tok {
            text: words.join(" "),
            kind,
            cap: head.cap,
            first: lexer.at == 0,
            stop: raw.get(end - 1).is_some_and(|r| r.stop),
        });
        lexer.at = end;
    }
    Some(toks)
}

/// Splits a "…, as HH:MM" tail off a question, when that is how it ends.
fn tail(raw: &mut Vec<Raw>) -> Option<String> {
    let word = |i: usize| raw.get(i).map_or("", |r| r.text.as_str());
    // "... and reply in the form YYYY-MM-DD": an instruction joined on.
    let joined = (1..raw.len()).rev().find(|k| {
        let linked =
            matches!(word(k - 1), "and" | "then") || raw.get(k - 1).is_some_and(|r| r.stop);
        leads(word(*k)) && linked
    });
    if let Some(k) = joined {
        let words: Vec<&str> = raw.get(k..)?.iter().map(|r| r.text.as_str()).collect();
        let text = words.join(" ");
        if form(&text).is_some() {
            let keep = k - usize::from(matches!(word(k - 1), "and" | "then"));
            raw.truncate(keep);
            return Some(text);
        }
    }
    let layout = |r: &Raw| r.text == "hh:mm" || r.text == "yyyy-mm-dd";
    let at = raw.iter().position(layout)?;
    let mut from = at;
    if from > 0 && word(from - 1) == "24-hour" {
        from -= 1;
    }
    if from > 0 && matches!(word(from - 1), "as" | "in" | "using") {
        from -= 1;
    }
    if from > 0
        && matches!(
            word(from - 1),
            "written" | "expressed" | "given" | "formatted"
        )
    {
        from -= 1;
    }
    let rest = raw.get(at + 1..)?;
    let plain = |r: &Raw| {
        matches!(
            r.text.as_str(),
            "format" | "form" | "notation" | "only" | "please"
        )
    };
    if from == 0 || !rest.iter().all(plain) {
        return None;
    }
    let pattern = word(at).to_string();
    raw.truncate(from);
    Some(format!("use {pattern}"))
}

/// A closing remark that only repeats "nothing but the answer".
fn remark(text: &str) -> bool {
    re!(
        r"^(?:please )?(?:(?:give|add|include|write|use) )?(?:no|nothing|do not (?:add|give|include|write)(?: any)?(?:thing)?)(?: other| else| more| extra| further| additional)*(?: text| words| explanation| commentary| working| reasoning| punctuation)?(?: please)?$"
    )
    .is_match(text)
}

/// The sentences of a prompt and the one reply layout it asks for.
pub(super) fn read(task: &str) -> Option<Problem> {
    if task.len() > 4096 {
        return None;
    }
    // Typographic marks are the only non-ASCII text that is read.
    let task = task
        .replace(['\u{2019}', '\u{2018}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .replace('\u{2014}', " - ")
        .replace('\u{2013}', "-");
    if !task.is_ascii() {
        return None;
    }
    let task = task
        .replace("e.g.", "for example")
        .replace("i.e.", "that is");
    let mut lines = Vec::new();
    let mut layout = None;
    let mut raw: Vec<Raw> = Vec::new();
    let mut close = |raw: &mut Vec<Raw>, asks: bool| -> Option<()> {
        if raw.is_empty() {
            return Some(());
        }
        let text = |raw: &[Raw]| {
            raw.iter()
                .map(|r| r.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let whole = text(raw);
        let found = match form(&whole) {
            Some(found) => Some(found),
            None if remark(&whole) => {
                raw.clear();
                return Some(());
            }
            None => tail(raw).and_then(|t| form(&t)),
        };
        if let Some(found) = found {
            if layout.is_some() {
                return None;
            }
            layout = Some(found);
            if form(&whole).is_some() {
                raw.clear();
                return Some(());
            }
        }
        lines.push(Line {
            toks: lex(raw)?,
            asks,
        });
        raw.clear();
        (lines.len() <= 40).then_some(())
    };
    for chunk in task.split_whitespace() {
        if chunk.bytes().all(|b| b == b'-') {
            if let Some(last) = raw.last_mut() {
                last.stop = true;
            }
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
        if !word.is_empty() {
            raw.push(Raw {
                text: word.to_ascii_lowercase(),
                cap: word.as_bytes().first().is_some_and(u8::is_ascii_uppercase),
                stop: stop || closes,
            });
        }
        if closes {
            close(&mut raw, asks)?;
        }
    }
    close(&mut raw, false)?;
    // An opening remark such as "Here is a puzzle about a water butt." says
    // nothing: no number, no name, no word that could change a meaning.
    let remark = lines.first().is_some_and(|line: &Line| {
        let talk = [
            "puzzle", "riddle", "question", "problem", "exercise", "teaser", "quiz",
        ];
        let plain = |(i, t): (usize, &Tok)| {
            let topic = t.text == "about" && line.toks.get(i + 1).is_some_and(Tok::word);
            t.word() && !t.proper() && (topic || !risky(&t.text))
        };
        !line.asks && line.has_any(&talk) && line.toks.iter().enumerate().all(plain)
    });
    if remark {
        lines.remove(0);
    }
    Some(Problem {
        lines,
        form: layout?,
    })
}
