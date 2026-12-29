//! Set phrases whose words mean nothing for the question: "end up", "I can't
//! remember", "on the back of", and names for the people spoken to.
use super::scan::{risky, Scan};
use super::text::ordinal;

impl Scan {
    /// Mark the words of set phrases as read.
    pub(super) fn idioms(&mut self) {
        // "First, ... Second, ...": a counting word that only numbers a sentence.
        for at in 0..self.toks.len() {
            let opens = at == 0 || self.sent(at - 1) != self.sent(at);
            let numbered =
                ordinal(self.low(at)).is_some() && self.toks.get(at + 1).is_some_and(|t| t.mark);
            if opens && numbered && matches!(self.low(at + 1), "," | ":") {
                self.take(at);
            }
        }
        // "Nobody can make out any more", "I can't remember", "I cannot work out": a denial about the asker,
        // not about the numbers.
        for at in 0..self.toks.len() {
            #[rustfmt::skip]
        const MINDS: &[&str] = &[
            "remember", "recall", "work", "figure", "tell", "see", "decide", "think", "solve", "know",
            "show", "display", "compute", "calculate", "evaluate", "make", "read", "known",
        ];
            let denies = self.low(at).ends_with("n't") || self.is(at, &["cannot", "not", "nobody"]);
            let denies = denies || self.seq(at, &["no", "longer"]);
            let mut next = at + 1;
            while next < at + 4
                && self.is(
                    next,
                    &[
                        "can", "be", "longer", "quite", "seem", "to", "really", "now", "easily",
                    ],
                )
            {
                next += 1;
            }
            // Calculators "don't show" a number; a die that does not show a 4 is
            // part of the question.
            let device = (at.saturating_sub(5)..at).any(|i| {
                self.is(
                    i,
                    &["calculator", "calculators", "computer", "phone", "screen"],
                )
            });
            let about = match self.low(next) {
                "show" | "display" => device,
                "make" => self.low(next + 1) == "out",
                _ => true,
            };
            if denies && about && self.is(next, MINDS) && self.sent(next) == self.sent(at) {
                let mut end = next + 1;
                while end < next + 4 && self.is(end, &["out", "any", "more", "anymore", "longer"]) {
                    end += 1;
                }
                self.take_all(at..end);
            }
        }
        // "..., folks!": the people spoken to.
        for at in 1..self.toks.len() {
            #[rustfmt::skip]
        let people = [
            "folks", "fans", "friends", "friend", "kids", "children", "guys", "team", "dear",
            "class", "readers", "everyone", "everybody", "gentlemen", "contestants", "players",
        ];
            let paired = self.is(at, &["folks", "fans", "readers", "friends"]);
            let from = if !paired || self.low(at - 1) == "," {
                at
            } else {
                at - 1
            };
            let opened = from > 0
                && self.low(from - 1) == ","
                && !risky(self.low(from))
                && self.num(from).is_none();
            let closed = self.sent(at + 1) != self.sent(at)
                || self.is(at + 1, &[",", "?"])
                || at + 1 == self.toks.len();
            if self.is(at, &people) && opened && closed {
                self.take_all(from..at + 1);
            }
        }
        // "Double-check my sum" doubles nothing, "end up with" ends nothing.
        for at in 0..self.toks.len() {
            if self.seq(at, &["no", "calculator"]) || self.seq(at, &["no", "calculators"]) {
                self.take_all(at..at + 2);
            }
            if self.seq(at, &["without", "a", "calculator"])
                || self.seq(at, &["without", "any", "calculator"])
            {
                self.take_all(at..at + 3);
            }
            if self.seq(at, &["welcome", "back"]) {
                self.take_all(at..at + 2);
            }
            if self.seq(at, &["on", "the", "back", "of"]) {
                self.take(at + 2);
            }
            if self.is(at, &["last"])
                && self.is(at + 1, &["night", "week", "month", "year", "summer"])
            {
                self.take(at);
            }
            if self.seq(at, &["in", "front", "of"])
                && self.is(at + 3, &["a", "an", "the", "me", "us", "you"])
                && self.has(&["dice"])
            {
                self.take(at + 1);
            }
            if self.seq(at, &["double", "check"])
                || self.seq(at, &["end", "up"])
                || self.seq(at, &["ends", "up"])
            {
                self.take_all(at..at + 2);
            }
        }
    }
}
