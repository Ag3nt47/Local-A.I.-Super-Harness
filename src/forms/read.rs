//! Reading rule sentences role by role while recording what was read.
//! A tool takes the phrases it understands wherever they sit; whatever is
//! left over must be plain scene-setting or the question is deferred.

use super::words::{CALENDAR, LOADED, NUMBER_WORDS, STOP};
use crate::harness::pattern::Regex;
use regex::Captures;

#[path = "gist.rs"]
mod gist;

/// How an unread word bears on the reading.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Weight {
    /// A function word.
    Light,
    /// An ordinary word that names or describes.
    Plain,
    /// A number, a symbol, a name or a word that changes a rule.
    Heavy,
}

struct Word<'a> {
    start: usize,
    end: usize,
    core: &'a str,
    quoted: bool,
}

/// Cuts a sentence into words, without the punctuation around them.
fn words(text: &str) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    for chunk in text.split(' ') {
        let begin = at;
        at += chunk.len() + 1;
        let lead = chunk.trim_start_matches(['(', '"', '\'']);
        let core = lead.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'']);
        if !core.bytes().any(|b| b.is_ascii_alphanumeric()) {
            // Dashes and stray punctuation carry nothing; other symbols do.
            if core.bytes().any(|b| !b"-&".contains(&b)) {
                let start = begin + (chunk.len() - lead.len());
                out.push(Word {
                    start,
                    end: start + core.len(),
                    core,
                    quoted: true,
                });
            }
            continue;
        }
        let start = begin + (chunk.len() - lead.len());
        out.push(Word {
            start,
            end: start + core.len(),
            core,
            quoted: chunk.contains('"'),
        });
    }
    out
}

/// A lower-case word without a possessive ending.
fn bare(core: &str) -> String {
    let lower = core.to_ascii_lowercase();
    let lower = lower.strip_suffix("'s").unwrap_or(&lower);
    lower.strip_suffix('\'').unwrap_or(lower).to_string()
}

/// Whether a word is the listed one, allowing a plural or verb ending.
pub(super) fn same(word: &str, listed: &str) -> bool {
    if word == listed {
        return true;
    }
    if !crate::harness::wordlist::may_match(word, listed) {
        return false;
    }
    // "entries" from "entry".
    let root = word
        .strip_suffix("ies")
        .or_else(|| word.strip_suffix("ied"));
    if root.is_some_and(|root| listed.strip_suffix('y') == Some(root)) {
        return true;
    }
    ["s", "es", "d", "ed", "ing"].iter().any(|ending| {
        word.strip_suffix(ending).is_some_and(|stem| {
            // "dropped" from "drop", "making" from "make".
            let doubled = stem
                .len()
                .checked_sub(1)
                .and_then(|cut| stem.get(..cut))
                .is_some_and(|short| short == listed && stem.ends_with(|c| listed.ends_with(c)));
            let silent = *ending == "ing" && listed.strip_suffix('e') == Some(stem);
            stem == listed || doubled || silent
        })
    })
}

#[derive(Clone)]
pub(super) struct Sentence<'a> {
    pub(super) text: &'a str,
    read: Vec<bool>,
    /// Words vouched for as harmless without anything being read.
    excused: Vec<bool>,
    /// Whole phrases known to say nothing, whatever stands around them.
    glossed: Vec<bool>,
    /// Set where a sentence is known by its form to play a role, though
    /// no single phrase of it was taken.
    serves: bool,
    /// Set for the sentence that asks what the question is after.
    asks: bool,
}

impl Sentence<'_> {
    fn is_read(&self, start: usize, end: usize) -> bool {
        self.read
            .get(start..end)
            .is_some_and(|span| span.iter().all(|r| *r))
    }

    fn is_excused(&self, start: usize, end: usize) -> bool {
        self.excused
            .get(start..end)
            .is_some_and(|span| span.iter().all(|e| *e))
    }

    fn is_glossed(&self, start: usize, end: usize) -> bool {
        self.glossed
            .get(start..end)
            .is_some_and(|span| span.iter().all(|g| *g))
    }

    fn any_read(&self, start: usize, end: usize) -> bool {
        self.read
            .get(start..end)
            .is_none_or(|span| span.iter().any(|r| *r))
    }

    fn mark(&mut self, start: usize, end: usize) {
        if let Some(span) = self.read.get_mut(start..end) {
            span.fill(true);
        }
    }
}

/// Words that turn a rule round. No list of noise can let one pass: the
/// phrase it stands in must be read or vouched for as a whole.
const DENIALS: &[&str] = &[
    "not", "never", "no", "nobody", "none", "nor", "neither", "cannot",
];

/// Whether a phrase took in a word of denial that its pattern does not
/// spell out, by way of an open place in the pattern.
fn swallows_denial(pattern: &Regex, phrase: &str) -> bool {
    let word = |text: &'_ str, denial: &str| {
        text.split(|c: char| !c.is_ascii_alphabetic())
            .any(|w| w.eq_ignore_ascii_case(denial))
    };
    DENIALS
        .iter()
        .any(|denial| word(phrase, denial) && !word(&pattern.as_str().replace("\\b", " "), denial))
}

/// One phrase found in a sentence.
pub(super) struct Hit<'a> {
    pub(super) at: usize,
    caps: Captures<'a>,
}

impl<'a> Hit<'a> {
    pub(super) fn get(&self, group: usize) -> Option<&'a str> {
        self.caps.get(group).map(|m| m.as_str())
    }

    pub(super) fn has(&self, group: usize) -> bool {
        self.caps.get(group).is_some()
    }

    pub(super) fn start(&self) -> usize {
        self.caps.get(0).map_or(0, |m| m.start())
    }

    pub(super) fn end(&self) -> usize {
        self.caps.get(0).map_or(0, |m| m.end())
    }
}

/// The rule sentences of a question and the record of what has been read.
pub(super) struct Page<'a> {
    sentences: Vec<Sentence<'a>>,
    /// Lower-case words from the records: any left unread is a loose end.
    names: Vec<String>,
    /// Words that are loaded for this kind of question only.
    loaded: &'static [&'static str],
    /// Words the question is about, such as its column names.
    subject: Vec<String>,
    /// Set when a rule that should be stated once is found twice.
    clash: bool,
    /// Whether a capital letter alone makes a word a name.
    capitals_name: bool,
}

impl<'a> Page<'a> {
    pub(super) fn new(
        sentences: &[&'a str],
        names: Vec<String>,
        loaded: &'static [&'static str],
    ) -> Self {
        Self {
            sentences: sentences
                .iter()
                .map(|text| Sentence {
                    text,
                    read: vec![false; text.len()],
                    excused: vec![false; text.len()],
                    glossed: vec![false; text.len()],
                    serves: false,
                    asks: false,
                })
                .collect(),
            names,
            loaded,
            subject: Vec::new(),
            clash: false,
            capitals_name: true,
        }
    }

    /// For questions whose rules speak of no record by name.
    pub(super) fn capitals_name_nothing(&mut self) {
        self.capitals_name = false;
    }

    pub(super) fn len(&self) -> usize {
        self.sentences.len()
    }

    pub(super) fn text(&self, at: usize) -> &'a str {
        self.sentences.get(at).map_or("", |s| s.text)
    }

    /// Whether a stretch of one sentence is still wholly unread.
    pub(super) fn is_unread(&self, at: usize, start: usize, end: usize) -> bool {
        self.sentences
            .get(at)
            .is_some_and(|sentence| !sentence.any_read(start, end))
    }

    pub(super) fn mark(&mut self, at: usize, start: usize, end: usize) {
        if let Some(sentence) = self.sentences.get_mut(at) {
            sentence.mark(start, end);
        }
    }

    fn unread_matches(&self, at: usize, pattern: &Regex) -> Vec<Captures<'a>> {
        let Some(sentence) = self.sentences.get(at) else {
            return Vec::new();
        };
        let text: &'a str = sentence.text;
        pattern
            .captures_iter(text)
            .filter(|caps| {
                caps.get(0).is_some_and(|m| {
                    !m.is_empty()
                        && !sentence.any_read(m.start(), m.end())
                        && !swallows_denial(pattern, m.as_str())
                })
            })
            .collect()
    }

    fn accept(&mut self, at: usize, caps: Captures<'a>) -> Hit<'a> {
        if let Some(m) = caps.get(0) {
            self.mark(at, m.start(), m.end());
        }
        Hit { at, caps }
    }

    /// The one place a phrase occurs. A second place spoils the page, since
    /// a rule given twice may have been given two ways.
    pub(super) fn take(&mut self, pattern: &Regex) -> Option<Hit<'a>> {
        let mut found = None;
        for at in 0..self.sentences.len() {
            for caps in self.unread_matches(at, pattern) {
                if found.is_some() {
                    self.clash = true;
                } else {
                    found = Some((at, caps));
                }
            }
        }
        let (at, caps) = found?;
        Some(self.accept(at, caps))
    }

    /// The first place a phrase occurs in a form the caller accepts.
    pub(super) fn take_if(
        &mut self,
        pattern: &Regex,
        accept: impl Fn(&Hit<'a>) -> bool,
    ) -> Option<Hit<'a>> {
        let hit = self.find(pattern).into_iter().find(|hit| accept(hit))?;
        self.mark(hit.at, hit.start(), hit.end());
        Some(hit)
    }

    /// Every place a phrase occurs, in reading order.
    pub(super) fn all(&mut self, pattern: &Regex) -> Vec<Hit<'a>> {
        let mut out = Vec::new();
        for at in 0..self.sentences.len() {
            for caps in self.unread_matches(at, pattern) {
                out.push(self.accept(at, caps));
            }
        }
        out
    }

    /// The first place a phrase occurs in one sentence.
    pub(super) fn take_in(&mut self, at: usize, pattern: &Regex) -> Option<Hit<'a>> {
        let caps = self.unread_matches(at, pattern).into_iter().next()?;
        Some(self.accept(at, caps))
    }

    /// Every place a phrase occurs in one sentence.
    pub(super) fn all_in(&mut self, at: usize, pattern: &Regex) -> Vec<Hit<'a>> {
        self.unread_matches(at, pattern)
            .into_iter()
            .map(|caps| self.accept(at, caps))
            .collect()
    }

    /// Marks every whole-word occurrence of a literal read from the records
    /// and returns where each one sits as (sentence, offset).
    pub(super) fn take_literal(&mut self, literal: &str) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        if literal.is_empty() {
            return out;
        }
        for at in 0..self.sentences.len() {
            let text = self.text(at);
            let edge = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
            let spots: Vec<usize> = text.match_indices(literal).map(|(i, _)| i).collect();
            for start in spots {
                let end = start + literal.len();
                let before = start.checked_sub(1).and_then(|i| text.as_bytes().get(i));
                let whole = edge(before) && edge(text.as_bytes().get(end));
                let fresh = self
                    .sentences
                    .get(at)
                    .is_some_and(|s| !s.any_read(start, end));
                if whole && fresh {
                    self.mark(at, start, end);
                    out.push((at, start));
                }
            }
        }
        out
    }

    /// `scene` is set for a sentence in which nothing was read: there a
    /// capital letter alone does not make a word a name from the records.
    fn weigh(&self, word: &Word, first: bool, scene: bool) -> Weight {
        let core = word.core;
        // Short forms that only introduce an example or a restatement,
        // and the writer speaking of themselves.
        if ["i.e", "e.g", "etc", "nb"].contains(&core.to_ascii_lowercase().as_str())
            || core == "I"
            || core.starts_with("I'")
        {
            return Weight::Light;
        }
        let plain = core
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'\'');
        let capitals = core.bytes().filter(u8::is_ascii_uppercase).count();
        let named = if first { capitals > 1 } else { capitals > 0 };
        if word.quoted || !plain || (named && !scene && self.capitals_name) {
            return Weight::Heavy;
        }
        let lower = bare(core);
        if lower.ends_with("n't") {
            return Weight::Heavy;
        }
        // An article is never a record that happens to be called "A".
        if core == "a" {
            return Weight::Light;
        }
        let heavy = |part: &str| {
            LOADED.contains(&part)
                || self.loaded.contains(&part)
                || NUMBER_WORDS.contains(&part)
                || CALENDAR.iter().any(|c| same(part, c))
                || self.names.iter().any(|n| n == part)
        };
        if heavy(&lower) || (lower.contains('-') && lower.split('-').any(heavy)) {
            return Weight::Heavy;
        }
        if STOP.contains(&lower.as_str()) {
            Weight::Light
        } else {
            Weight::Plain
        }
    }

    /// Every unread place a phrase occurs, without marking it as read.
    pub(super) fn find(&self, pattern: &Regex) -> Vec<Hit<'a>> {
        let mut out = Vec::new();
        for at in 0..self.sentences.len() {
            for caps in self.unread_matches(at, pattern) {
                out.push(Hit { at, caps });
            }
        }
        out
    }

    /// The unread words, in lower case.
    pub(super) fn loose(&self) -> Vec<String> {
        let mut out = Vec::new();
        for sentence in &self.sentences {
            for word in words(sentence.text) {
                if !sentence.is_read(word.start, word.end) {
                    out.push(bare(word.core));
                }
            }
        }
        out
    }
}

/// The lower-case words of the record rows, for spotting loose names.
pub(super) fn record_words(rows: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for row in rows {
        for piece in row.split(|c: char| !c.is_ascii_alphabetic() && c != '\'') {
            let lower = piece.to_ascii_lowercase();
            if lower.len() >= 2 && !STOP.contains(&lower.as_str()) && !out.contains(&lower) {
                out.push(lower);
            }
        }
    }
    out
}
