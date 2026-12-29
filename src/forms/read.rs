//! Reading rule sentences role by role while recording what was read.
//! A tool takes the phrases it understands wherever they sit; whatever is
//! left over must be plain scene-setting or the question is deferred.

use super::words::{CALENDAR, LOADED, NUMBER_WORDS, SCENE_BARRED, STOP};
use regex::{Captures, Regex};

/// Unread plain words allowed in a sentence that was otherwise understood.
const SPARE_WORDS: usize = 12;
/// Scene-setting sentences allowed at each end of the rules.
const SCENE_SENTENCES: usize = 2;

/// How an unread word bears on the reading.
#[derive(Clone, Copy, PartialEq)]
enum Weight {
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
fn same(word: &str, listed: &str) -> bool {
    if word == listed {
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
}

impl Sentence<'_> {
    fn is_read(&self, start: usize, end: usize) -> bool {
        self.read
            .get(start..end)
            .is_some_and(|span| span.iter().all(|r| *r))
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
    /// Set when a rule that should be stated once is found twice.
    clash: bool,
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
                })
                .collect(),
            names,
            loaded,
            clash: false,
        }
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
                caps.get(0)
                    .is_some_and(|m| !m.is_empty() && !sentence.any_read(m.start(), m.end()))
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
        // Short forms that only introduce an example or a restatement.
        if ["i.e", "e.g", "etc"].contains(&core.to_ascii_lowercase().as_str()) {
            return Weight::Light;
        }
        let plain = core
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'\'');
        let capitals = core.bytes().filter(u8::is_ascii_uppercase).count();
        let named = if first { capitals > 1 } else { capitals > 0 };
        if word.quoted || !plain || (named && !scene) {
            return Weight::Heavy;
        }
        let lower = bare(core);
        if lower.ends_with("n't") {
            return Weight::Heavy;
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

    /// Reads the rest of one sentence as a bag of words: every group in
    /// `need` must be present ("a|b" accepts either) and every unread word
    /// must be a function word, listed in `allow` or `more`, or one of at
    /// most `slack` plain words. Returns the sentence taken.
    pub(super) fn bag(
        &mut self,
        need: &[&str],
        allow: &[&str],
        more: &[&str],
        slack: usize,
    ) -> Option<usize> {
        let at =
            (0..self.sentences.len()).find(|at| self.bag_fits(*at, need, allow, more, slack))?;
        let end = self.text(at).len();
        self.mark(at, 0, end);
        Some(at)
    }

    /// As `bag`, for one given sentence.
    pub(super) fn bag_in(
        &mut self,
        at: usize,
        need: &[&str],
        allow: &[&str],
        more: &[&str],
        slack: usize,
    ) -> bool {
        let fits = self.bag_fits(at, need, allow, more, slack);
        if fits {
            let end = self.text(at).len();
            self.mark(at, 0, end);
        }
        fits
    }

    /// Marks one hit as read and reads the rest of its sentence as a bag;
    /// nothing is marked when the bag does not fit.
    pub(super) fn bag_fits_after(&mut self, hit: &Hit<'a>, need: &[&str], allow: &[&str]) -> bool {
        let Some(before) = self.sentences.get(hit.at).cloned() else {
            return false;
        };
        self.mark(hit.at, hit.start(), hit.end());
        let fits = self.bag_in(hit.at, need, allow, &[], 1);
        if !fits {
            if let Some(slot) = self.sentences.get_mut(hit.at) {
                *slot = before;
            }
        }
        fits
    }

    /// As `bag_in`, for the stretch between commas around one position,
    /// when a sentence holds a second rule that is read separately.
    pub(super) fn bag_clause(
        &mut self,
        at: usize,
        pos: usize,
        need: &[&str],
        allow: &[&str],
        more: &[&str],
        slack: usize,
    ) -> bool {
        let text = self.text(at);
        let lo = text
            .get(..pos)
            .and_then(|before| before.rfind(", "))
            .map_or(0, |i| i + 2);
        let hi = text
            .get(pos..)
            .and_then(|after| after.find(", "))
            .map_or(text.len(), |i| pos + i);
        let fits = self.span_fits(at, (lo, hi), need, allow, more, slack);
        if fits {
            self.mark(at, lo, hi);
        }
        fits
    }

    fn bag_fits(
        &self,
        at: usize,
        need: &[&str],
        allow: &[&str],
        more: &[&str],
        slack: usize,
    ) -> bool {
        self.span_fits(at, (0, usize::MAX), need, allow, more, slack)
    }

    fn span_fits(
        &self,
        at: usize,
        (lo, hi): (usize, usize),
        need: &[&str],
        allow: &[&str],
        more: &[&str],
        slack: usize,
    ) -> bool {
        let Some(sentence) = self.sentences.get(at) else {
            return false;
        };
        let mut met = vec![false; need.len()];
        let mut spare: Vec<String> = Vec::new();
        let mut seen = false;
        for (i, word) in words(sentence.text).iter().enumerate() {
            if sentence.is_read(word.start, word.end) || word.start < lo || word.end > hi {
                continue;
            }
            seen = true;
            let lower = bare(word.core);
            let listed = |list: &[&str]| {
                list.iter().any(|entry| same(&lower, entry))
                    || (lower.contains('-')
                        && lower
                            .split('-')
                            .all(|part| list.iter().any(|entry| same(part, entry))))
            };
            let mut wanted = false;
            for (slot, group) in met.iter_mut().zip(need) {
                if group.split('|').any(|option| same(&lower, option)) {
                    *slot = true;
                    wanted = true;
                }
            }
            if wanted || listed(allow) || listed(more) {
                // A listed word still may not be a symbol or a quotation.
                if word.quoted || word.core.bytes().any(|b| b.is_ascii_digit()) {
                    return false;
                }
                continue;
            }
            match self.weigh(word, i == 0, false) {
                Weight::Light => {}
                Weight::Plain => {
                    if !spare.contains(&lower) {
                        spare.push(lower);
                    }
                }
                Weight::Heavy => return false,
            }
        }
        seen && spare.len() <= slack && met.iter().all(|m| *m)
    }

    /// Whether everything said has been accounted for: no unread number,
    /// name, symbol or loaded word, no rule stated twice, and nothing
    /// unread in the middle of the rules.
    pub(super) fn settled(&self) -> bool {
        if self.clash {
            return false;
        }
        let mut untouched = Vec::new();
        for sentence in &self.sentences {
            let all = words(sentence.text);
            let mut spare = 0;
            let read_any = all.iter().any(|w| sentence.is_read(w.start, w.end));
            for (i, word) in all.iter().enumerate() {
                if sentence.is_read(word.start, word.end) {
                    continue;
                }
                match self.weigh(word, i == 0, !read_any) {
                    Weight::Light => {}
                    Weight::Plain => spare += 1,
                    Weight::Heavy => {
                        return false;
                    }
                }
            }
            if read_any && spare > SPARE_WORDS {
                return false;
            }
            // A sentence with nothing read may set the scene, but may not
            // speak of single records, of the reply or of what must be done.
            if !read_any
                && all
                    .iter()
                    .any(|word| SCENE_BARRED.contains(&bare(word.core).as_str()))
            {
                return false;
            }
            untouched.push(!read_any && !all.is_empty());
        }
        // Sentences with nothing read may only open or close the rules.
        let last = untouched.len().saturating_sub(SCENE_SENTENCES);
        untouched
            .iter()
            .enumerate()
            .all(|(i, bare)| !bare || i <= SCENE_SENTENCES || i >= last)
    }

    /// As `settled`, for a rule that must be understood in every sentence.
    pub(super) fn settled_fully(&self) -> bool {
        self.settled()
            && self.sentences.iter().all(|sentence| {
                words(sentence.text)
                    .iter()
                    .any(|word| sentence.is_read(word.start, word.end))
            })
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
