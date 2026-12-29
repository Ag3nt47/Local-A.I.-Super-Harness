//! The instruction on how to reply, found at the end of a question in
//! whatever words it comes and taken off.
use super::scan::{risky, Scan};
use super::text::{ordinal, Reply};

/// What an instruction on how to reply may ask to leave out.
#[rustfmt::skip]
const LEFT_OUT: &[&str] = &[
    "any", "else", "other", "extra", "additional", "further", "text", "words", "word",
    "explanation", "explanations", "working", "workings", "units", "unit", "commentary",
    "comments", "punctuation", "spaces", "reasoning", "steps", "symbols", "or", "and",
    "more", "besides", "at", "all", "needed", "necessary", "required", "sentence", "sentences",
];

impl Scan {
    /// Whether the stretch is nothing but an instruction on how to reply.
    /// Also says how many words outside the usual ones it let pass.
    fn form(&self, range: std::ops::Range<usize>) -> Option<(Reply, usize)> {
        #[rustfmt::skip]
        const VERBS: &[&str] = &[
            "reply", "answer", "respond", "give", "write", "type", "return", "provide", "state",
            "report", "enter", "output", "express", "present", "submit", "supply", "send", "tell",
        ];
        const TELLS: &[&str] = &[
            "only", "just", "alone", "please", "simply", "solely", "purely", "bare", "should",
            "must", "wanted",
        ];
        #[rustfmt::skip]
        const FILLERS: &[&str] = &[
            "with", "in", "as", "using", "by", "the", "a", "an", "your", "my", "me", "it", "its",
            "this", "that", "single", "final", "whole", "plain", "exact", "be", "is", "to",
            "written", "expressed", "given", "form", "of", "like", "itself", "result", "value",
            "probability", "chance", "for", "and", "i", "need", "want", "such", "eg", "example",
            "pattern", "format", "down", "out", "back", "you", "consist", "are", "required", "needed",
            "here", "on", "own", "line", "one", "response", "will", "do", "shape", "style", "say",
        ];
        const NUMERIC: &[&str] = &[
            "number",
            "integer",
            "numeral",
            "numerals",
            "count",
            "figure",
            "figures",
            "digits",
            "digit",
            "numeric",
            "numerical",
            "numerically",
        ];
        #[rustfmt::skip]
        const FRACTIONAL: &[&str] = &[
            "fraction", "a/b", "p/q", "m/n", "x/y", "reduced", "simplified", "common", "simple",
            "proper", "irreducible", "lowest", "simplest", "terms", "fully", "completely",
        ];
        const CODES: &[&str] = &[
            "code",
            "pin",
            "combination",
            "string",
            "sequence",
            "password",
            "passcode",
        ];
        #[rustfmt::skip]
        const SPARE: &[&str] = &[
            "folks", "dear", "everyone", "friends", "thanks", "thank", "kindly", "resulting",
            "possible", "far", "giving", "find", "fill", "blanks", "gaps", "complete", "full",
            "enough",
            "combination", "code", "pin", "missing", "restored", "correct", "right", "them", "many",
            "how", "would", "good", "could", "can", "suffices",
        ];
        if range.len() > 26 || range.is_empty() {
            return None;
        }
        let (mut numeric, mut fractional, mut digits, mut told) = (false, false, None, false);
        let mut strange = 0;
        let mut as_form = false;
        let mut at = range.start;
        while at < range.end {
            let tok = self.toks.get(at)?;
            let word = tok.low.as_str();
            let next = self.low(at + 1);
            at += 1;
            if tok.mark {
                continue;
            }
            if matches!(word, "no" | "without" | "nothing" | "not") {
                // The rest only lists what to leave out.
                let rest = self.toks.get(at..range.end)?;
                if !rest
                    .iter()
                    .all(|tok| tok.mark || LEFT_OUT.contains(&tok.low.as_str()))
                {
                    return None;
                }
                told = true;
                break;
            }
            // "A single number is all I need."
            if word == "all" && self.is(at, &["i", "we", "you", "that"]) {
                told = true;
                continue;
            }
            // "The digits count for one." is a statement, not a form.
            if word == "count" && next == "for" {
                return None;
            }
            // "..., as a fraction in lowest terms".
            as_form |= at == range.start + 1 && matches!(word, "as" | "using" | "giving" | "in");
            told |= VERBS.contains(&word) || TELLS.contains(&word);
            if word == "one" && matches!(next, "digit" | "digits") {
                digits = Some(1);
                continue;
            }
            if VERBS.contains(&word) || TELLS.contains(&word) || FILLERS.contains(&word) {
                continue;
            }
            if matches!(next, "digit" | "digits") && tok.num.is_some() {
                digits = tok.num;
            } else if NUMERIC.contains(&word) {
                // "The number of ..." may be a count of something else than
                // what the question is about.
                if next == "of" && !(digits.is_some() && self.is(at + 2, &["number", "code"])) {
                    let noun = self.low(at + 1);
                    let same = (0..range.start).any(|i| self.seq(i, &["how", "many", noun]));
                    if !same || at + 1 >= range.end {
                        return None;
                    }
                    at += 2;
                }
                numeric = true;
            } else if FRACTIONAL.contains(&word) || re!(r"^\d{1,3}/\d{1,3}$").is_match(word) {
                fractional = true;
            } else if !(CODES.contains(&word) && digits.is_some()) {
                // A word or two outside the usual ones may pass: polite ones,
                // and the name of the number ("the file number").
                strange += 1;
                let named = NUMERIC.contains(&next) && !risky(word) && ordinal(word).is_none();
                if !(named || SPARE.contains(&word)) || strange > 2 {
                    return None;
                }
            }
        }
        // "Fraction in lowest terms.": a sentence of nothing but the form.
        let whole = self.bounds(self.sent(range.start)) == range;
        let bare = whole && strange == 0 && !range.clone().any(|i| self.low(i) == "?");
        if !(told || bare || (as_form && strange == 0)) {
            return None;
        }
        let reply = if fractional {
            digits.is_none().then_some(Reply::Fraction)
        } else if let Some(count) = digits {
            Some(Reply::Digits(count))
        } else {
            numeric.then_some(Reply::Number)
        };
        reply.map(|reply| (reply, strange))
    }

    /// Whether a sentence only asks for no more than the answer: "No
    /// explanation needed.", "Give it without any other text."
    fn neutral(&self, range: std::ops::Range<usize>) -> bool {
        const OPENS: &[&str] = &[
            "give", "write", "send", "reply", "respond", "answer", "it", "them", "with", "please",
        ];
        let turn = range
            .clone()
            .find(|at| self.is(*at, &["no", "without", "nothing"]));
        turn.is_some_and(|turn| {
            (range.start..turn).all(|at| self.is(at, OPENS))
                && turn + 1 < range.end
                && (turn + 1..range.end).all(|at| {
                    self.toks.get(at).is_some_and(|tok| tok.mark)
                        || self.is(at, LEFT_OUT)
                        || self.is(at, OPENS)
                })
        })
    }

    /// Take the instruction on how to reply off the end. `None` when two
    /// instructions disagree.
    pub(super) fn peel(&mut self) -> Option<()> {
        for _ in 0..3 {
            let Some(last) = self.toks.last().map(|tok| tok.sent) else {
                break;
            };
            let whole = self.bounds(last);
            if self.neutral(whole.clone()) {
                self.toks.truncate(whole.start);
                continue;
            }
            let mut cut = None;
            let all = self.form(whole.clone());
            if let Some((form, 0)) = all {
                cut = Some((whole.start, form, true));
            } else {
                // The instruction may close a sentence that also asks.
                for start in whole.start + 1..whole.end {
                    let opens = self.toks.get(start - 1).is_some_and(|tok| tok.mark)
                        || self.is(start - 1, &["and", "then", "so"]);
                    if !opens {
                        continue;
                    }
                    if let Some((form, _)) = self.form(start..whole.end) {
                        // The joiner goes with the instruction.
                        let from = if self.is(start - 1, &["and", "then", "so"]) {
                            start - 1
                        } else {
                            start
                        };
                        cut = Some((from, form, false));
                        break;
                    }
                }
            }
            // A sentence with words of its own is an instruction only if
            // no ending of it is one by itself.
            if let (None, Some((form, _))) = (cut, all) {
                cut = Some((whole.start, form, true));
            }
            let Some((from, form, whole)) = cut else {
                break;
            };
            self.reply = match (self.reply, form) {
                (None, form) => Some(form),
                (Some(earlier), form) if earlier == form => Some(form),
                (Some(Reply::Number), Reply::Digits(n))
                | (Some(Reply::Digits(n)), Reply::Number) => Some(Reply::Digits(n)),
                _ => return None,
            };
            self.toks.truncate(from);
            if !whole {
                break;
            }
        }
        Some(())
    }
}
