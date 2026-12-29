//! The text patterns of the solvers, at about half the memory.
//!
//! `\w`, `\d` and `\b` mean every script there is, and the tables for that
//! make up most of a small pattern. A request is nearly always plain ASCII,
//! where the short forms match exactly the same text. So each pattern is
//! compiled with the short forms, and as written only when a text with other
//! characters arrives.
use regex::{CaptureMatches, Captures, Error, Match, Matches, Replacer, Split};
use std::{borrow::Cow, sync::OnceLock};

pub(crate) struct Regex {
    ascii: regex::Regex,
    /// The pattern as written. Empty when the short forms changed nothing.
    written: Option<Written>,
}

struct Written {
    source: Box<str>,
    full: OnceLock<regex::Regex>,
}

/// Spell out the classes that differ outside ASCII.
fn ascii(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() * 2);
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('d') => out.push_str("[0-9]"),
            Some('D') => out.push_str("[^0-9]"),
            Some('w') => out.push_str("[0-9A-Za-z_]"),
            Some('W') => out.push_str("[^0-9A-Za-z_]"),
            // `\b{start}` and its kind stay as they are.
            Some('b') if chars.peek() != Some(&'{') => out.push_str(r"(?-u:\b)"),
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

impl Regex {
    pub fn new(pattern: &str) -> Result<Self, Error> {
        let short = ascii(pattern);
        Ok(Self {
            ascii: regex::Regex::new(&short)?,
            written: (short != pattern).then(|| Written {
                source: pattern.into(),
                full: OnceLock::new(),
            }),
        })
    }

    fn on(&self, text: &str) -> &regex::Regex {
        match &self.written {
            Some(written) if !text.is_ascii() => written
                .full
                .get_or_init(|| regex::Regex::new(&written.source).expect("a checked pattern")),
            _ => &self.ascii,
        }
    }

    pub fn as_str(&self) -> &str {
        match &self.written {
            Some(written) => &written.source,
            None => self.ascii.as_str(),
        }
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.on(text).is_match(text)
    }

    pub fn find<'h>(&self, text: &'h str) -> Option<Match<'h>> {
        self.on(text).find(text)
    }

    pub fn find_at<'h>(&self, text: &'h str, start: usize) -> Option<Match<'h>> {
        self.on(text).find_at(text, start)
    }

    pub fn find_iter<'r, 'h>(&'r self, text: &'h str) -> Matches<'r, 'h> {
        self.on(text).find_iter(text)
    }

    pub fn captures<'h>(&self, text: &'h str) -> Option<Captures<'h>> {
        self.on(text).captures(text)
    }

    pub fn captures_at<'h>(&self, text: &'h str, start: usize) -> Option<Captures<'h>> {
        self.on(text).captures_at(text, start)
    }

    pub fn captures_iter<'r, 'h>(&'r self, text: &'h str) -> CaptureMatches<'r, 'h> {
        self.on(text).captures_iter(text)
    }

    pub fn replace<'h, R: Replacer>(&self, text: &'h str, by: R) -> Cow<'h, str> {
        self.on(text).replace(text, by)
    }

    pub fn replace_all<'h, R: Replacer>(&self, text: &'h str, by: R) -> Cow<'h, str> {
        self.on(text).replace_all(text, by)
    }

    pub fn split<'r, 'h>(&'r self, text: &'h str) -> Split<'r, 'h> {
        self.on(text).split(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATTERNS: &[&str] = &[
        r"\b\w+\b",
        r"(?i)\bk\w*s\b",
        r"\d+(?:\.\d+)?",
        r"[\w'-]+",
        r"[^\w\s]+",
        r"\W+|\D",
        r"(?x) \b (\d{1,2}) : (\d\d) \b # \d is a digit",
        r"\\b\\d|\\",
        r"^.\b",
    ];

    #[test]
    fn short_forms_match_the_same_plain_text() {
        let mut seed = 7u32;
        let alphabet = br"aKs_Z09 .,'-:\bd#";
        for pattern in PATTERNS {
            let (ours, theirs) = (
                Regex::new(pattern).unwrap(),
                regex::Regex::new(pattern).unwrap(),
            );
            assert_eq!(ours.as_str(), *pattern);
            for _ in 0..400 {
                let text: String = (0..24)
                    .map(|_| {
                        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                        alphabet[(seed >> 16) as usize % alphabet.len()] as char
                    })
                    .collect();
                let spans = |found: Matches| found.map(|m| m.range()).collect::<Vec<_>>();
                assert_eq!(
                    spans(ours.find_iter(&text)),
                    spans(theirs.find_iter(&text)),
                    "{pattern} on {text:?}"
                );
            }
        }
    }

    #[test]
    fn other_scripts_use_the_pattern_as_written() {
        for pattern in PATTERNS {
            let (ours, theirs) = (
                Regex::new(pattern).unwrap(),
                regex::Regex::new(pattern).unwrap(),
            );
            for text in [
                "José owes Zoë ٣ €",
                "naïve K 12:30",
                "Ωmega_9 – ß",
                "日本 7",
            ] {
                assert_eq!(
                    ours.replace_all(text, "<$0>"),
                    theirs.replace_all(text, "<$0>"),
                    "{pattern} on {text}"
                );
            }
        }
    }
}
