//! Settling a page that was read by its roles alone: each tool takes the
//! phrases that fix its rules and vouches for the words its roles are
//! known to use; whatever is then left over must be idle talk.

use super::super::idle;
use super::{bare, same, words, Page, Sentence, Weight, Word, DENIALS};
use crate::harness::pattern::Regex;

/// Whether a sentence speaks of what is not so. A rule told in the past
/// ("if the scores were level") is a rule all the same.
fn supposes(text: &str) -> bool {
    let text =
        re!(r"(?i)\bwere (?:the same|equal|level|tied|identical)\b").replace_all(text, "tied");
    re!(r"(?i)\bnot (?:not|never|no)\b|(?:^|[,;] )no [a-z]+ (?:is|are) (?:not|never)\b|\bwhat if\b|\bwere to\b|\b(?:suppose|supposing|imagine|pretend|hypothetical(?:ly)?)\b|\bif (?:the|a|an|any|each|every|all|no|no one|nobody|he|she|they|we|it|there|this|that|these|those|one|someone|(?-i:[A-Z][a-z]+))\b[^,;]* (?:were|had|would|could)\b")
        .is_match(&text)
        || overturns(&text)
}

/// Whether a word of a sentence about the reply says how to write it, as
/// in "in Latin letters" or "with upside-down numbers".
fn manner(before: &str, after: &str) -> bool {
    re!(r"(?i)\b(?:in|into|as|with|using|by|on) (?:[a-z-]+ )?$").is_match(before)
        && !re!(r"(?i) (?:the|a|an|our|my|your|this|that|its|their|her|his|each|every|two|three) $").is_match(before)
        // "With the codes as keys", "and the new app wants it".
        || re!(r"(?i)\b(?:(?:and|plus|also) the|(?:with|as|on) (?:the|an?|one|its own|separate)) (?:[a-z-]+ )?$").is_match(before)
            && !re!(r"(?i)\bobject with the (?:[a-z-]+ )?$").is_match(before)
            && !re!(r"(?i)^(?: [a-z-]+){0,5}(?: \([a-z ]+\))? as (?:the |a )?(?:keys?|values?|numbers?)\b|^ (?:[a-z]+ )?(?:has|have|wants?|needs?|asks?|asked)\b").is_match(after)
}

/// Whether a sentence takes back what such rules are there for: things
/// that are not left out, spellings or neighbours that do matter.
fn overturns(text: &str) -> bool {
    let matters = re!(
        r"(?i)\b(?:has|have|makes?|made) (?:(?:an?|every|each|any|some) )?(?:bearing|effect|difference|influence|impact)\b"
    );
    let denied = re!(
        r"(?i)(?:\b(?:not|never|nor|neither|nothing|nobody|without|no [a-z]+)|n't)\b[^.;,]*\b(?:have|has|makes?|made)\b"
    );
    re!(r"(?i)\bas (?:they|it|he|she|we) (?:were|was|had|did) (?:last|before|then|in|on|at)\b|\bfor the (?:last|first|second|next|other) (?:one|two|three)\b|\bstarting (?:from|with|at) the (?:second|third|last|end|bottom)\b|\bin (?:another|a different|any other|some other) order\b|(?:\bnot|\bnever|n't) (?:be |to be |being )?(?:excluded|left out|skipped|omitted|dropped|discarded|ignored)\b|\b(?:leave out|leave|drop|omit|skip|exclude|ignore|remove) no\b|(?:^|[,;] |\band )no [a-z -]{3,70}(?:is|are|be) (?:to be )?(?:omitted|left out|dropped|excluded|skipped|ignored)\b|\bno (?:other )?days?\b[^.;]*\b(?:except|but|other than)\b")
        .is_match(text)
        || matters.is_match(text) && !denied.is_match(text)
}

impl Page<'_> {
    /// Marks the listed words as read wherever one sentence still holds
    /// them unread: words a role uses without changing what it says.
    pub(in super::super) fn excuse(&mut self, at: usize, list: &[&str]) {
        let Some(sentence) = self.sentences.get(at) else {
            return;
        };
        let spans: Vec<(usize, usize)> = words(sentence.text)
            .iter()
            .filter(|word| !sentence.is_read(word.start, word.end))
            .filter(|word| {
                let lower = bare(word.core);
                !word.quoted
                    && !DENIALS.contains(&lower.as_str())
                    && !lower.bytes().any(|b| b.is_ascii_digit())
                    && list.iter().any(|entry| same(&lower, entry))
            })
            .map(|word| (word.start, word.end))
            .collect();
        if let Some(sentence) = self.sentences.get_mut(at) {
            for (start, end) in spans {
                if let Some(span) = sentence.excused.get_mut(start..end) {
                    span.fill(true);
                }
            }
        }
    }

    /// Vouches for whole phrases, wherever they stand.
    pub(in super::super) fn excuse_phrases(&mut self, pattern: &Regex) {
        for hit in self.find(pattern) {
            self.excuse_span(hit.at, hit.start(), hit.end());
        }
    }

    /// Vouches for the words of denial inside whole phrases, read or not.
    pub(in super::super) fn denials(&mut self, pattern: &Regex) {
        for at in 0..self.sentences.len() {
            self.denials_in(at, pattern);
        }
    }

    /// As `denials`, in one sentence.
    pub(in super::super) fn denials_in(&mut self, at: usize, pattern: &Regex) {
        let text = self.text(at);
        let spans: Vec<(usize, usize)> = pattern
            .find_iter(text)
            .flat_map(|m| {
                words(text).into_iter().filter(move |w| {
                    m.start() <= w.start
                        && w.end <= m.end()
                        && DENIALS.contains(&bare(w.core).as_str())
                })
            })
            .map(|w| (w.start, w.end))
            .collect();
        for (start, end) in spans {
            self.excuse_span(at, start, end);
        }
    }

    pub(in super::super) fn excuse_span(&mut self, at: usize, start: usize, end: usize) {
        if let Some(span) = self
            .sentences
            .get_mut(at)
            .and_then(|sentence| sentence.glossed.get_mut(start..end))
        {
            span.fill(true);
        }
    }

    /// As `excuse`, in every sentence a pattern is found in.
    pub(in super::super) fn excuse_where(&mut self, pattern: &Regex, list: &[&str]) {
        for at in self.places(pattern) {
            self.excuse(at, list);
        }
    }

    /// The sentences a pattern is found in, read or not.
    pub(in super::super) fn places(&self, pattern: &Regex) -> Vec<usize> {
        (0..self.sentences.len())
            .filter(|at| pattern.is_match(self.text(*at)))
            .collect()
    }

    /// Whether anything in a sentence has been read.
    pub(in super::super) fn touched(&self, at: usize) -> bool {
        self.sentences
            .get(at)
            .is_some_and(|sentence| sentence.read.iter().any(|r| *r))
    }

    /// How many words of a stretch are neither read, vouched for nor mere
    /// function words.
    pub(in super::super) fn unknown(&self, at: usize, start: usize, end: usize) -> usize {
        self.sentences.get(at).map_or(0, |sentence| {
            words(sentence.text)
                .iter()
                .filter(|w| start <= w.start && w.end <= end)
                .filter(|w| {
                    !sentence.is_read(w.start, w.end)
                        && !sentence.is_excused(w.start, w.end)
                        && !sentence.is_glossed(w.start, w.end)
                })
                .filter(|w| self.weigh(w, false, true) != Weight::Light)
                .count()
        })
    }

    /// Counts a sentence as read: its form shows which role it plays.
    pub(in super::super) fn serve(&mut self, at: usize) {
        if let Some(sentence) = self.sentences.get_mut(at) {
            sentence.serves = true;
        }
    }

    /// Marks a sentence as the request the whole question makes.
    pub(in super::super) fn asks(&mut self, at: usize) {
        if let Some(sentence) = self.sentences.get_mut(at) {
            sentence.asks = true;
        }
    }

    /// Vouches for single words of one sentence, read or not.
    pub(in super::super) fn gloss(&mut self, at: usize, list: &[&str]) {
        let spans: Vec<(usize, usize)> = words(self.text(at))
            .iter()
            .filter(|word| !word.quoted && list.contains(&bare(word.core).as_str()))
            .map(|word| (word.start, word.end))
            .collect();
        for (start, end) in spans {
            self.excuse_span(at, start, end);
        }
    }

    /// Adds words that this kind of question is about.
    pub(in super::super) fn knows<'w>(&mut self, words: impl IntoIterator<Item = &'w str>) {
        for word in words {
            if word != "left" {
                self.subject.push(word.to_ascii_lowercase());
            }
            for part in word.split(|c: char| !c.is_ascii_alphabetic() && c != '-') {
                if part.len() > 1 && !["in", "out", "off", "from", "to", "left"].contains(&part) {
                    self.subject.push(part.to_ascii_lowercase());
                }
            }
        }
    }

    /// Whether everything was read or is known to say nothing: no rule was
    /// given two ways, nothing is supposed, and no word is left over that
    /// could change the task.
    pub(in super::super) fn rest_is_idle(&self) -> bool {
        !self.clash
            && self.loose_ends().is_empty()
            && !self.sentences.iter().any(|s| supposes(s.text))
    }

    /// The words of a sentence that no role read or vouched for. Where no
    /// role read anything, only whole phrases can be vouched for.
    fn left_over<'t>(sentence: &Sentence<'t>) -> (bool, Vec<Word<'t>>) {
        let all = words(sentence.text);
        let read = sentence.serves || all.iter().any(|w| sentence.is_read(w.start, w.end));
        let left = all
            .into_iter()
            .filter(|w| !sentence.is_read(w.start, w.end) && !sentence.is_glossed(w.start, w.end))
            .filter(|w| {
                // "Except" is a role's own word only before what it read.
                let excepts = ["except", "excluding", "unless"].contains(&bare(w.core).as_str());
                let next = sentence.text.len().min(w.end + 45);
                !read
                    || !sentence.is_excused(w.start, w.end)
                    || excepts && !sentence.any_read(w.end, next)
            })
            .collect();
        (read, left)
    }

    /// Every word that may say something, with its sentence.
    fn loose_ends(&self) -> Vec<(String, &str)> {
        let left: Vec<(bool, Vec<Word<'_>>)> =
            self.sentences.iter().map(|s| Self::left_over(s)).collect();
        let texts: Vec<Vec<String>> = self
            .sentences
            .iter()
            .map(|s| words(s.text).iter().map(|w| w.core.to_string()).collect())
            .collect();
        let mut out = Vec::new();
        for (i, ((read, over), sentence)) in left.iter().zip(&self.sentences).enumerate() {
            let Some(all) = texts.get(i) else { continue };
            let starts: Vec<usize> = words(sentence.text).iter().map(|w| w.start).collect();
            let form = idle::form(sentence.text, all);
            let formed = *read || sentence.asks || form.is_some();
            // Function words around a phrase that was vouched for.
            let framed =
                over.len() < all.len() && over.iter().all(|w| idle::framing(&bare(w.core)));
            if !formed && !framed && !over.is_empty() {
                out.push(("(form)".to_string(), sentence.text));
            }
            // What a colon leads to may be a statement of its own.
            let tail = re!(r"(?:: |i\.e\. |e\.g\. )[A-Z][a-z]* [a-z]")
                .find(sentence.text)
                .and_then(|m| Some(m.start() + m.as_str().find(' ')? + 1));
            if let Some(tail) = tail {
                let unread = words(sentence.text)
                    .iter()
                    .filter(|w| w.start >= tail)
                    .all(|w| !sentence.is_read(w.start, w.end));
                let bound = words(sentence.text)
                    .iter()
                    .filter(|w| w.start >= tail && !sentence.is_glossed(w.start, w.end))
                    .all(|w| idle::framing(&bare(w.core)));
                let text = sentence.text.get(tail..).unwrap_or("");
                let words: Vec<String> = words(text).iter().map(|w| w.core.to_string()).collect();
                if unread && !bound && idle::form(text, &words).is_none() {
                    out.push(("(form)".to_string(), sentence.text));
                }
            }
            // Said of the reply, a strange word is a wish: "in Latin letters".
            let wish = *read && re!(r"\bJSON\b|(?i)^(?:please |just |then |now )*(?:reply|respond|answer|output|return|give|write|send|state)\b").is_match(sentence.text);
            let speaks = wish || re!(r"(?i)^(?:from [^,]*, )?(?:please |just |then |now )*(?:reply|respond|answer|output|return|give|send|state)\b|\bHH:MM\b|\b(?:answer|reply) (?:is to|should|must|shall) be\b").is_match(sentence.text);
            // "... and the date" asks for more than the reply is known to hold.
            if speaks
                && re!(r"(?i)\b(?:and|plus|also) the (?:date|day|month|year)$")
                    .is_match(sentence.text)
            {
                out.push(("(form)".to_string(), sentence.text));
            }
            let scene = sentence.asks || (!*read && idle::tells_scene(sentence.text, all));
            for word in over {
                // A sign between two terms says no more than the terms.
                if ["=", "->", "=>", "|", "/"].contains(&word.core) {
                    continue;
                }
                let at = starts.iter().position(|s| *s == word.start).unwrap_or(0);
                let weight = self.weigh(word, at == 0, !*read);
                let lower = bare(word.core);
                let known = |w: &str| {
                    let own = form.filter(|_| !*read && !sentence.asks);
                    if own == Some(idle::Form::Scene) && idle::shapes(w) {
                        return false;
                    }
                    own.map_or_else(
                        || {
                            if wish {
                                idle::requests(w)
                            } else {
                                idle::harmless(w)
                            }
                        },
                        |form| idle::suits(form, w),
                    ) || self.subject.iter().any(|entry| same(w, entry))
                        || idle::topic(&texts, i, w)
                };
                // What a strange noun may modify is any known thing.
                let thing = |w: &str| known(w) || (wish && idle::harmless(w));
                // "On one line each", "as a table", "and the date".
                let before = sentence.text.get(..word.start).unwrap_or("");
                let after = sentence.text.get(word.end..).unwrap_or("");
                let manner = speaks && manner(before, after);
                let shaped = manner && (idle::shapes(&lower) || lower == "table");
                // "This booking sheet", "the phone system": which records, or
                // who they are for.
                let told = wish
                    && idle::harmless(&lower)
                    && all.get(at + 1).is_some_and(|next| {
                        let next = bare(next);
                        idle::harmless(&next) && !idle::glue(&next)
                    })
                    && sentence.text.get(..word.start).is_some_and(|before| {
                        re!(r"(?i)(?:^|[^a-z])(?:this|the|our|my|a) (?:[a-z-]+ )?$").is_match(before)
                            && !re!(r"(?i)\b(?:with|plus|and|also|as|on|in) (?:the|our|my|a) (?:[a-z-]+ )?$").is_match(before)
                    });
                let fine = weight != Weight::Heavy
                    && !shaped
                    && if *read {
                        weight == Weight::Light || known(&lower) || told || idle::beside(&lower)
                    } else {
                        known(&lower) && !idle::points_back(all, at, known)
                    };
                let barred = !*read
                    && form == Some(idle::Form::Scene)
                    && !sentence.asks
                    && idle::shapes(&lower);
                let named = || {
                    !barred
                        && !shaped
                        && !manner
                        && (idle::modifies(all, at, thing)
                            || (scene && idle::names_thing(all, at, thing)))
                };
                if !fine && (weight == Weight::Heavy || !named()) {
                    out.push((lower, sentence.text));
                }
            }
        }
        out.extend(self.turns());
        out
    }

    /// Unread turns that limit or extend a rule, though every word of them
    /// is plain: "and one more", "for the first week", "when it rains".
    fn turns(&self) -> Vec<(String, &str)> {
        let bound = re!(r"(?i)(?:\d[^.;]{0,30}|\b(?:two|three) )$");
        let place = re!(
            r"(?i)^(?:place|round|semi|quarter|column|field|part|day|to|of|three|two|four|lasts|among)"
        );
        let turn = re!(
            r"(?i)\b(?:(or) (?:more|less|fewer|so)|and (?:one|two|a few|some) more|(?:to|on|until|from) the (?:next|other|previous|second|third) day|(?:for|in|of|on|from|by|with|at) the (?:first|last|next|second|third|other|previous) ([a-z]+)|(?:when|unless|until|whenever) (?:it|they) (?:(?:is|are) )?([a-z]+)|starts? (?:over|again)|(?:put|add|keep|leave) (?:them|it|those|these)|(?:put|add|count|take|keep|leave|set) the (?:next|rest|others?|last)|before (?:lunch|noon|dinner)|swap them|as an? (?:table|list|chart|sentence|total)|in (?:words|pairs|figures|roman numerals)|on (?:one|a single|its own) line(?: each)?|one on each line|(?:the|of the) (?:line|row|entry) (?:before|after|above|below) it|of the (?:line|row|entry|one) (?:before|after|above|below)|(?:would|'d) like [^.;]* in an? (?:table|list|chart)|(?:with the [a-z]+ at the end|after each|and the (?:date|day|month|year|time|total))$|twice|half price|find the difference)\b"
        );
        self.find(turn)
            .into_iter()
            .filter(|hit| {
                let before = self.text(hit.at).get(..hit.start()).unwrap_or("");
                let known = if hit.has(1) {
                    bound.is_match(before)
                } else {
                    hit.get(2)
                        .or(hit.get(3))
                        .is_some_and(|noun| place.is_match(noun))
                        || re!(r"(?i)\b(?:each other|one another|every other [a-z]+|the others) $")
                            .is_match(before)
                };
                !known
                    && self
                        .sentences
                        .get(hit.at)
                        .is_some_and(|s| !s.is_glossed(hit.start(), hit.end()))
            })
            .map(|hit| (hit.get(0).unwrap_or("").to_string(), self.text(hit.at)))
            .collect()
    }
}
