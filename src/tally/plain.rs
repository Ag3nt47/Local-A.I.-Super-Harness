//! Words a loose reader may pass over without knowing them. Inside a
//! question, and after the last thing read in a statement, an unknown word
//! may narrow or turn round what is asked ("how many losing tickets"), so
//! there every word has to be plain, or be one the text uses elsewhere.
use super::scan::{risky, scan, split, Scan, Tok, DENIALS};

/// Everyday words that neither narrow nor change what is asked.
#[rustfmt::skip]
const PLAIN: &[&str] = &[
    "a", "an", "the", "of", "in", "on", "at", "to", "from", "for", "with", "by", "as", "into",
    "onto", "along", "among", "amongst", "between", "upon", "within", "over", "up", "out", "off",
    "i", "we", "you", "he", "she", "it", "they", "me", "us", "him", "her", "them", "my", "our",
    "your", "his", "its", "their", "mine", "myself", "this", "that", "these", "those", "there",
    "here", "is", "are", "was", "were", "am", "be", "been", "being", "do", "does", "did", "done",
    "has", "have", "had", "having", "can", "could", "will", "would", "shall", "should", "must",
    "may", "might", "need", "needs", "and", "or", "but", "so", "then", "now", "also", "too",
    "what", "which", "who", "whose", "when", "where", "how", "many", "much", "if", "while", "all",
    "each", "every", "any", "both", "some", "such", "other", "others", "one", "ones", "exact",
    "exactly", "possible", "possibly", "different", "distinct", "single", "whole", "total",
    "altogether", "overall", "combined", "simply", "just", "only", "please", "question", "find",
    "determine", "calculate", "compute", "work", "figure", "tell", "say", "state", "give",
    "gives", "given", "count", "counts", "identify", "name", "establish", "decide", "deduce",
    "evaluate", "know", "knows", "known", "knowing", "see", "sees", "ask", "asked", "asks",
    "asking", "told", "want", "wants", "wondering", "wonder", "like", "likes", "help", "try",
    "check", "sought", "required", "get", "gets", "got", "obtain", "obtained", "obtains",
    "receive", "result", "results", "resulting", "make", "makes", "made", "making", "come",
    "comes", "end", "happen", "happens", "arise", "arises", "exist", "exists", "meet", "meets",
    "meeting", "satisfy", "satisfies", "satisfying", "fulfil", "fulfils", "fulfill", "obey",
    "obeys", "respect", "respects", "respecting", "fit", "fits", "fitting", "pass", "passes",
    "qualify", "qualifies", "conform", "agree", "agrees", "comply", "follow", "following",
    "follows", "condition", "conditions", "rule", "rules", "requirement", "requirements",
    "constraint", "constraints", "criteria", "wish", "wishes", "demands", "information", "facts",
    "fact", "clue", "clues", "hint", "hints", "answer", "puzzle", "problem", "situation", "case",
    "table", "above", "below", "way", "ways", "time", "number", "numbers", "integer", "integers",
    "value", "values", "numeral", "digit", "digits", "range", "list", "set", "n", "x", "exercise",
    "inclusive", "inclusively", "included", "including", "ends", "endpoints", "limits", "true",
    "hold", "holds", "sum", "correct", "actual", "actually", "really", "good", "hey", "hi",
    "hello", "thanks", "thank", "well", "ok", "okay", "yet", "still", "about", "again", "same",
    "not", "no", "than", "more", "less", "least", "most", "remainder", "remainders", "divided",
    "division", "original", "natural", "positive", "says", "said", "until", "next", "even", "odd",
    "contain", "contains", "containing", "appear", "appears", "appearing", "use", "uses", "using",
    "used", "written", "called", "somewhere", "anywhere", "place", "places", "swears", "claims",
    "confirms", "mentions", "task", "form", "standing", "unless", "except", "excluding",
    "something", "trying", "anybody", "somebody", "someone", "anyone", "itself", "enough",
    "cannot", "equal", "sure", "certain", "hear", "heard", "learn", "learned", "learnt",
    "revealed", "remember", "recall", "remembers", "recalls", "always", "keep", "keeps", "kept",
    "take", "takes", "consider", "discard", "drop", "throw", "cross",
];

/// Kinds of number a reader cannot test for.
#[rustfmt::skip]
const SORTS: &[&str] = &[
    "fibonacci", "happy", "sad", "perfect", "leap", "lucky", "abundant", "deficient", "harshad",
    "niven", "mersenne", "armstrong", "catalan", "lucas", "pell", "bell", "fermat", "euler",
    "kaprekar", "smith", "weird", "evil", "sphenic", "vampire", "emirp", "oblong", "semiprime",
    "round",
];

/// Endings that make a word before "numbers" tell what sort they are.
#[rustfmt::skip]
const SORTED: &[&str] = &[
    "al", "ar", "ic", "ive", "ful", "ous", "ing", "ed", "ent", "ant", "ble", "less", "ish", "ite",
];

const NUMBERS: &[&str] = &["number", "numbers", "integer", "integers", "year", "years"];

const CODES: &[&str] = &["code", "pin", "combination", "passcode", "password"];

/// A word without its ending: "winning" and "winner" are both "win".
pub(super) fn stem(word: &str) -> &str {
    let bare = ["ings", "ing", "ers", "er", "ed", "es", "s", "e"]
        .iter()
        .find_map(|end| word.strip_suffix(end).filter(|stem| stem.len() >= 3))
        .unwrap_or(word);
    let mut ends = bare.bytes().rev();
    match (ends.next(), ends.next()) {
        (Some(a), Some(b)) if a == b && bare.len() > 3 => {
            bare.get(..bare.len() - 1).unwrap_or(bare)
        }
        _ => bare,
    }
}

impl Scan {
    /// Whether the word at `at` says what sort of number is meant: a
    /// "triangular number" but not a "house number".
    pub(super) fn sorts(&self, at: usize) -> bool {
        #[rustfmt::skip]
        const FINE: &[&str] = &[
            "serial", "original", "final", "resulting", "positive", "missing", "finished",
            "completed", "restored", "displayed", "recorded", "actual",
        ];
        let low = self.low(at);
        let free = self
            .toks
            .get(at)
            .is_some_and(|tok| !tok.used && !tok.mark && tok.num.is_none());
        free && self.is(at + 1, NUMBERS)
            && !FINE.contains(&low)
            && (SORTS.contains(&low)
                || SORTED.iter().any(|end| low.len() > 4 && low.ends_with(end)))
    }

    /// Whether the word at `at` is unread and means nothing to the reader.
    fn strange(&self, at: usize, known: &[&str]) -> bool {
        let Some(tok) = self.toks.get(at) else {
            return false;
        };
        let low = tok.low.as_str();
        if tok.used || tok.mark || tok.num.is_some() || PLAIN.contains(&low) || known.contains(&low)
        {
            return false;
        }
        // "Aren't", "couldn't": a denial, which the reader accounts for.
        if low.ends_with("n't") || DENIALS.contains(&low) {
            return false;
        }
        // The things a number counts, and what a number belongs to.
        let counted = at > 0 && self.toks.get(at - 1).is_some_and(|tok| tok.num.is_some());
        let label =
            self.low(at + 1) == "count" || self.is(at + 1, NUMBERS) || self.is(at + 1, CODES);
        // A name.
        let opens = at == 0 || self.sent(at - 1) != tok.sent;
        // Someone spoken to: "Contestants, ...".
        let called = opens && self.low(at + 1) == ",";
        let person = called
            || !opens
                && self.low(at - 1) != "many"
                && tok.raw.starts_with(|c: char| c.is_ascii_uppercase())
                && !self.sorts(at);
        !(counted || (label && !self.sorts(at)) || person || self.names(at) || self.echoed(at))
    }

    /// Whether the word at `at` only names someone, something or a place:
    /// "the teacher", "in the orchard", "of the office door". What is said
    /// of something ("the reverse of") and extremes are not mere names.
    fn names(&self, at: usize) -> bool {
        #[rustfmt::skip]
        const LEADS: &[&str] = &[
            "a", "an", "the", "my", "his", "her", "our", "your", "their", "this", "that", "both",
        ];
        #[rustfmt::skip]
        const VERBS: &[&str] = &[
            "is", "are", "was", "were", "do", "does", "did", "can", "could", "will", "would",
            "must", "should", "has", "have", "had", "make", "makes", "get", "gets", "to", "on",
            "in", "at", "for", "from", "with", "by", "and", "or", "but", "when", "if", "that",
            "which", "who", "so", "as", "along", "given", "remembers", "recalls", "knows", "says",
            "swears", "claims", "confirms", "mentions", "thinks",
        ];
        let low = self.low(at);
        #[rustfmt::skip]
        let places = ["chest", "forest", "nest", "guest", "priest", "harvest", "contest", "crest", "west"];
        let extreme = low.ends_with("most") || (low.ends_with("est") && !places.contains(&low));
        let ends = |at: usize| {
            self.sent(at) != self.sent(at - 1)
                || self.toks.get(at).is_none_or(|tok| tok.mark || tok.used)
                || self.is(at, VERBS)
        };
        let led = |at: usize| at > 0 && self.is(at - 1, LEADS);
        // "The office door": two nouns together.
        let asked = at > 1
            && self.is(
                at - 2,
                &["can", "could", "does", "do", "did", "will", "would", "may"],
            );
        let first = led(at) && (asked || ends(at + 1) || ends(at + 2));
        let place = at > 2
            && self.is(
                at - 3,
                &["in", "on", "of", "at", "from", "into", "onto", "for"],
            );
        let second = place && led(at - 1) && ends(at + 1);
        // "A row of flowers".
        let rows =
            at > 1 && self.low(at - 1) == "of" && self.is(at - 2, &["row", "line", "bag", "box"]);
        // "The reciprocal of ..." is not the thing itself.
        let counts = self.toks.get(at + 2).is_some_and(|tok| tok.num.is_some());
        let of = !rows && self.low(at + 1) == "of" && !counts;
        // "They queue for cake."
        let aim = at > 0
            && self.low(at - 1) == "for"
            && !self.asking(self.sent(at))
            && self
                .toks
                .get(at + 1)
                .is_none_or(|tok| tok.mark || tok.sent != self.sent(at));
        !extreme && !of && !self.sorts(at) && (first || second || rows || aim)
    }

    /// Whether what a test is said of is the number itself, not something
    /// made from it: "the number's successor", "its mirror image".
    pub(super) fn direct(&self, range: std::ops::Range<usize>) -> bool {
        let turn = ["when", "if", "whose", "that", "which", "whenever", "where"];
        let start = range
            .clone()
            .rev()
            .find(|at| self.is(*at, &turn))
            .unwrap_or(range.start);
        (start..range.end).all(|at| {
            let owned = self.toks.get(at + 1).is_some()
                && self.is(at, NUMBERS)
                && self.toks.get(at).is_some_and(|tok| tok.raw.contains('\''));
            !owned && (self.names(at) || !self.strange(at, &[]))
        })
    }

    /// Whether a word that leads up to something leads to nothing: "contain
    /// a, and", "by 9 or or 15". Part of the text is missing there.
    pub(super) fn torn(&self) -> bool {
        const LEADS: &[&str] = &[
            "a", "an", "the", "of", "by", "than", "or", "and", "plus", "least", "most",
        ];
        const JOINS: &[&str] = &["and", "or", "where", "but"];
        (0..self.toks.len()).any(|at| {
            let next = self
                .toks
                .get(at + 1)
                .filter(|tok| tok.sent == self.sent(at));
            let ends = next.is_none_or(|tok| matches!(tok.low.as_str(), "," | ";" | ")" | "?"));
            let joins = next.is_some_and(|tok| JOINS.contains(&tok.low.as_str()));
            let raw = self.toks.get(at).is_some_and(|tok| tok.raw == tok.low);
            let verb = self.is(at, &["are", "is"]) && self.is(at + 1, &["and", "or"]);
            let place = at > 0
                && self.is(at, &["by", "of"])
                && self.is(at - 1, &["marked", "called", "made", "power", "powers"]);
            let place = place || self.seq(at, &["than", "or"]);
            raw && !place && (verb || (self.is(at, LEADS) && (ends || joins)))
        })
    }

    /// Whether nothing unknown stands where it could change the question:
    /// in a sentence that asks, or after the last thing read in a statement.
    pub(super) fn clear(&self, known: &[&str]) -> bool {
        let last = self.toks.last().map_or(0, |tok| tok.sent);
        (0..=last).all(|sent| {
            let bounds = self.bounds(sent);
            let from = if self.asking(sent) {
                bounds.start
            } else {
                let read = bounds
                    .clone()
                    .rev()
                    .find(|at| self.toks.get(*at).is_some_and(|tok| tok.used));
                read.unwrap_or(bounds.end)
            };
            (from..bounds.end).all(|at| !self.strange(at, known))
        }) && !(0..self.toks.len()).any(|at| self.sorts(at))
    }
}

/// The words of stock phrases that say nothing about the question: "Here is
/// what I know.", "All of these hold."
#[rustfmt::skip]
const STOCK: &[&str] = &[
    "here", "is", "are", "what", "i", "we", "you", "know", "known", "the", "following", "facts",
    "clues", "rules", "conditions", "hints", "these", "this", "that", "it", "help", "me", "please",
    "thanks", "thank", "remember", "told", "given", "note", "so", "now", "and", "of", "them",
    "all", "hold", "holds", "apply", "must", "be", "true", "met", "situation", "details", "data",
    "information", "with", "a", "an", "about", "to", "have", "has", "been", "was", "were", "will",
    "can", "do", "does", "there", "then", "number", "answer", "result", "itself", "enough", "fine",
];

fn is_stock(word: &str) -> bool {
    STOCK.contains(&word)
}

impl Scan {
    /// Whether a statement is only said in passing: a stock phrase or, where
    /// the text opens, a greeting, a heading or the asker's own trouble.
    fn aside(&self, range: std::ops::Range<usize>, opens: bool) -> bool {
        #[rustfmt::skip]
        const GREETINGS: &[&str] = &[
            "hi", "hello", "hey", "dear", "good", "morning", "afternoon", "evening", "welcome",
            "greetings",
        ];
        const HEADS: &[&str] = &[
            "question",
            "query",
            "puzzle",
            "riddle",
            "problem",
            "quiz",
            "exercise",
            "challenge",
        ];
        let words: Vec<usize> = range
            .filter(|at| self.toks.get(*at).is_some_and(|tok| !tok.mark && !tok.used))
            .collect();
        let greets = |at: &usize| self.is(*at, GREETINGS);
        if words
            .iter()
            .all(|at| is_stock(self.low(*at)) || (opens && greets(at)))
        {
            return true;
        }
        if !opens
            || words.iter().any(|at| {
                let quick = *at > 0 && self.low(*at - 1) == "quick" && self.low(*at) == "one";
                !quick && risky(self.low(*at)) && !self.is(*at, &["again", "given"])
            })
        {
            return false;
        }
        // "Office raffle question.": a name for what follows.
        #[rustfmt::skip]
        let points = ["the", "a", "an", "this", "that", "each", "every", "any", "of", "to", "my", "your", "its"];
        let heads = words.len() <= 4
            && words.last().is_some_and(|at| self.is(*at, HEADS))
            && !words.iter().any(|at| self.is(*at, &points));
        // "I have forgotten the code to my safe."
        let asker = words
            .first()
            .is_some_and(|at| self.is(*at, &["i", "we", "help"]));
        let trouble = words
            .iter()
            .any(|at| self.is(*at, &["forgot", "forgotten", "locked"]));
        let thing = words.iter().any(|at| self.is(*at, CODES));
        let known = |at: &usize| {
            self.is(*at, &["forgot", "forgotten", "locked", "little", "again"])
                || self.is(*at, CODES)
                || !self.strange(*at, &[])
        };
        // "Hi, quick one from the gallery team."
        let hail = words.first().is_some_and(greets)
            && words.get(1..4).is_some_and(|at| {
                at.first()
                    .is_some_and(|at| self.seq(*at, &["quick", "one", "from"]))
            });
        // "I'm locked out of the supply room."
        let outside = words.windows(4).any(|at| {
            at.first()
                .is_some_and(|at| self.seq(*at, &["locked", "out", "of", "the"]))
        });
        // "You are given a bag of coins."
        let given = words
            .first()
            .is_some_and(|at| self.seq(*at, &["you", "are", "given", "a"]))
            && words.iter().skip(4).all(|at| !self.strange(*at, &[]));
        heads
            || hail
            || given
            || (asker && outside && words.len() <= 8)
            || (asker && trouble && thing && words.iter().all(known))
    }

    /// Whether something is to be dropped: "Take off one.", "Leave out the
    /// trays."
    pub(super) fn docked(&self) -> bool {
        let verbs = [
            "take", "takes", "took", "taken", "taking", "knock", "knocked",
        ];
        (0..self.toks.len()).any(|at| {
            let off = self.low(at) == "off"
                && (at.saturating_sub(3)..at)
                    .any(|i| self.is(i, &verbs) && self.sent(i) == self.sent(at));
            off || self.seq(at, &["leave", "out"]) || self.seq(at, &["leaves", "out"])
        })
    }

    /// Whether some statement was passed over without being understood. It
    /// may add a rule, drop a thing or ask for more, wherever it stands: the
    /// first sentence of a text no less than one in the middle.
    pub(super) fn strays(&self) -> bool {
        let last = self.toks.last().map_or(0, |tok| tok.sent);
        (0..=last).any(|sent| {
            let bounds = self.bounds(sent);
            !(bounds.is_empty()
                || self.asking(sent)
                || self.read(bounds.clone())
                || (self.row(sent) && (self.row(sent + 1) || (sent > 0 && self.row(sent - 1))))
                || self.aside(bounds, sent == 0))
        })
    }

    /// Whether a sentence is a line of a table, "red: 3", that was read.
    fn row(&self, sent: usize) -> bool {
        let line = self.toks.get(self.bounds(sent)).unwrap_or(&[]);
        matches!(line, [name, mark, count] if name.num.is_none() && mark.low == ":" && count.used)
    }

    /// Whether a reader learned something from a statement. A lone "one",
    /// or a word that was read elsewhere too, is taken in passing and proves
    /// nothing ("Each digit is worth six."); then the other words have to
    /// belong to the rest of the text.
    fn read(&self, range: std::ops::Range<usize>) -> bool {
        #[rustfmt::skip]
        const WEAK: &[&str] = &[
            "one", "keep", "keeps", "kept", "keeping", "back", "together", "all", "each", "both",
            "every", "only", "same", "no", "not",
        ];
        let used = |at: usize| self.toks.get(at).is_some_and(|tok| tok.used && !tok.mark);
        let value = |at: usize| self.toks.get(at).and_then(|tok| tok.num);
        let news = |at: usize| {
            let again = |i: usize| match value(at) {
                Some(number) => value(i) == Some(number),
                None => stem(self.low(i)) == stem(self.low(at)),
            };
            // "It has four digits" states the size, however often it is said.
            let size = value(at).is_some() && self.is(at + 1, &["digit", "digits"]);
            size || !self.is(at, WEAK)
                && !(0..self.toks.len()).any(|i| !range.contains(&i) && used(i) && again(i))
        };
        if range.clone().any(|at| used(at) && news(at)) {
            return true;
        }
        range.clone().any(used)
            && range.clone().all(|at| {
                // What is said about things already named may be put with
                // these, none of which alters a number.
                #[rustfmt::skip]
                const LINKS: &[&str] = &[
                    "its", "their", "in", "from", "at", "appears", "appear", "occurs", "put", "random",
                    "hidden",
                ];
                let plain =
                    |tok: &Tok| tok.mark || is_stock(&tok.low) || LINKS.contains(&tok.low.as_str());
                used(at) || self.toks.get(at).is_none_or(plain) || self.echoed(at)
            })
    }

    /// Whether the word stands, in some form, elsewhere in the text too.
    fn echoed(&self, at: usize) -> bool {
        let own = stem(self.low(at));
        self.toks
            .iter()
            .enumerate()
            .any(|(i, tok)| i != at && !tok.mark && stem(&tok.low) == own)
    }
}

/// Whether a sentence no reader took anything from is a stock phrase, a
/// greeting or a heading.
pub(super) fn aside(text: &str) -> bool {
    text.trim().is_empty() || split(text).is_some_and(|scan| scan.aside(0..scan.toks.len(), true))
}

/// Whether a stretch of text holds nothing but plain words, words the
/// reader knows and names of people and places.
pub(super) fn mere(text: &str, known: &[&str]) -> bool {
    text.trim().is_empty()
        || scan(text).is_some_and(|scan| (0..scan.toks.len()).all(|at| !scan.strange(at, known)))
}
