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
    "contain", "contains", "containing", "appear", "appears", "appearing", "occur",
    "occurs", "occurring", "use", "uses", "using", "used", "written", "called", "somewhere", "anywhere", "place", "places", "swears", "claims",
    "confirms", "mentions", "task", "form", "standing", "unless", "except", "excluding",
    "something", "trying", "anybody", "somebody", "someone", "anyone", "itself", "enough",
    "cannot", "equal", "sure", "certain", "hear", "heard", "learn", "learned", "learnt",
    "revealed", "remember", "recall", "remembers", "recalls", "always", "keep", "keeps", "kept",
    "take", "takes", "consider", "discard", "drop", "throw", "cross",
];

/// Words that only set a scene or join a fact to it. A reader that takes
/// something from a statement has to know every other word of it, since any
/// other verb may deny, wish or take away what follows.
#[rustfmt::skip]
const SCENE: &[&str] = &[
    "numbered", "consecutively", "run", "runs", "running", "carry", "carries", "carrying", "bear",
    "bears", "bearing", "lie", "stand", "stands", "today", "tonight", "morning", "afternoon",
    "evening", "quick", "namely", "suppose", "imagine", "say", "plan", "plans", "planning",
    "insists", "insist", "insisted", "asks", "requires", "note", "notes", "reads", "read", "shows",
    "reported", "reports", "reveals", "announces", "announced", "unknown", "marked", "marks",
    "covers", "cover", "covered", "garbled", "smudged", "locked", "protected", "through", "came",
    "goes", "go", "went", "come", "hold", "holding", "sits", "directly", "straight", "long",
    "blindly", "small", "large", "big", "museum", "office", "school",
    "shop", "club", "pub", "quiz", "raffle", "exercise", "team", "crew", "house", "crowd", "game",
    "curator", "assigning", "hook", "rail", "mud", "tombola", "navigator", "guide", "host",
    "referee",
    "games", "room", "keypad", "basket", "drum", "box", "bag", "jar", "locker", "cabinet", "label",
    "album", "scanner", "record", "records", "sign", "symbol", "wanted", "looking",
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
        // "A 7 followed by", "by 6 burns": after a digit or a divisor stands
        // no counted thing.
        // "Ten different banners", "9 banners".
        // "Eight different potted plants": a plural after the word that
        // describes it, so that a verb cannot pass for the noun.
        let described = at > 1
            && self.is(at - 2, &["different", "distinct"])
            && self.sent(at - 2) == tok.sent
            && !self.toks.get(at - 1).is_some_and(|tok| tok.mark)
            && low.ends_with('s')
            && !self.low(at - 1).ends_with('s');
        let first = if described {
            at - 2
        } else if at > 0 && self.is(at - 1, &["different", "distinct"]) {
            at - 1
        } else {
            at
        };
        let counted = first > 0
            && self
                .toks
                .get(first - 1)
                .is_some_and(|tok| tok.num.is_some())
            && !(first > 1 && self.is(first - 2, &["a", "an", "digit", "by", "than"]));
        // "The old number" is another one.
        let another = self.is(at, &["old", "older", "former", "previous", "prior"]);
        let label = !another
            && (self.low(at + 1) == "count" || self.is(at + 1, NUMBERS) || self.is(at + 1, CODES));
        // A name.
        let opens = at == 0 || self.sent(at - 1) != tok.sent;
        // Someone spoken to: "Contestants, ...".
        let called = opens && self.low(at + 1) == "," && !low.ends_with("ly");
        // "Ann sees that ...".
        let teller = opens
            && tok.raw.starts_with(|c: char| c.is_ascii_uppercase())
            && !low.ends_with('s')
            && !low.ends_with("ly")
            && self.is(
                at + 1,
                &["sees", "says", "knows", "learns", "hears", "tells", "has"],
            );
        let person = called
            || teller
            || !opens
                && self.low(at - 1) != "many"
                && tok.raw.starts_with(|c: char| c.is_ascii_uppercase())
                && !self.sorts(at);
        !(counted
            || self.actor(at)
            || self.forgot(at)
            || (label && !self.sorts(at))
            || person
            || (self.names(at) && !another)
            || self.known_again(at))
    }

    /// Whether the word at `at` only says who does something at the opening of
    /// the text: "A florist lines up eight plants", "A seed merchant knows
    /// that ...". The verb has to be one of handling things or of knowing.
    fn actor(&self, at: usize) -> bool {
        #[rustfmt::skip]
        const HANDLES: &[&str] = &[
            "lines", "arranges", "places", "puts", "hangs", "stacks", "sets", "lays", "packs",
            "sorts", "displays",
        ];
        const KNOWS: &[&str] = &["knows", "remembers", "recalls", "sees", "learns"];
        const THINGS: &[&str] = &["a", "an", "the", "his", "her", "their", "some"];
        if self.sent(at) != self.sent(0) || !self.is(0, &["a", "an", "the"]) {
            return false;
        }
        let word = |i: usize| {
            self.toks
                .get(i)
                .is_some_and(|tok| !tok.mark && tok.num.is_none())
        };
        // One or two words name the actor: "a florist", "a seed merchant".
        (2..4).any(|verb| {
            let handles = self.is(verb, HANDLES) && {
                let next = verb + 1 + usize::from(self.is(verb + 1, &["up", "out"]));
                self.toks.get(next).is_some_and(|tok| tok.num.is_some()) || self.is(next, THINGS)
            };
            let knows = self.is(verb, KNOWS) && self.low(verb + 1) == "that";
            (1..=verb).contains(&at) && (1..verb).all(word) && (handles || knows)
        })
    }

    /// Whether the word at `at` says that a code was forgotten, which is why
    /// it is asked for: "I have forgotten the four-digit code of my lock".
    fn forgot(&self, at: usize) -> bool {
        self.is(at, &["forgot", "forgotten"])
            && self.is(at + 1, &["the", "my", "a", "his", "her", "our", "their"])
            && (at + 2..at + 6).any(|i| self.is(i, CODES) && self.sent(i) == self.sent(at))
    }

    /// Whether a word is known from elsewhere in the text: the question asks
    /// about it, or it names a thing there. A verb that is only repeated
    /// ("Ann denies ..., Ann denies ...") stays unknown.
    fn known_again(&self, at: usize) -> bool {
        const LEADS: &[&str] = &[
            "a", "an", "the", "my", "his", "her", "our", "your", "their", "this", "these", "those",
            "all", "each", "every", "any", "many", "no",
        ];
        let own = stem(self.low(at));
        let mut others = (0..self.toks.len()).filter(|i| {
            !self.toks.get(*i).is_some_and(|tok| tok.mark) && stem(self.low(*i)) == own
        });
        let asked = |i: usize| self.asking(self.sent(i));
        let led = |i: usize| {
            i > 0
                && (self.is(i - 1, LEADS)
                    || self.toks.get(i - 1).is_some_and(|tok| tok.num.is_some()))
        };
        self.echoed(at) && (asked(at) || others.any(|i| asked(i) || led(i)))
    }

    /// Whether the word at `at` only names someone, something or a place:
    /// "the teacher", "in the orchard", "of the office door". What is said
    /// of something ("the reverse of") and extremes are not mere names.
    fn names(&self, at: usize) -> bool {
        #[rustfmt::skip]
        const LEADS: &[&str] = &[
            "a", "an", "the", "my", "his", "her", "our", "your", "their", "this", "both",
        ];
        #[rustfmt::skip]
        const VERBS: &[&str] = &[
            "is", "are", "was", "were", "do", "does", "did", "can", "could", "will", "would",
            "must", "should", "has", "have", "had", "make", "makes", "get", "gets", "to", "on",
            "in", "at", "for", "from", "with", "by", "and", "or", "but", "when", "if", "that",
            "which", "who", "so", "as", "along", "given", "remembers", "recalls", "knows", "says",
            "swears", "claims", "confirms", "mentions", "thinks", "be", "insists", "wants",
            "holds", "contains",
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
        // "In that series" points at a thing; "a row that closes" does not.
        let points = |at: usize| {
            at > 1
                && self.low(at - 1) == "that"
                && self.is(at - 2, &["in", "on", "of", "at", "from", "for"])
        };
        let led = |at: usize| at > 0 && (self.is(at - 1, LEADS) || points(at));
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
                &[
                    "in", "on", "of", "at", "from", "into", "onto", "for", "along",
                ],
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
        // "The museum guide is", and at the opening "Parking permits are".
        let begins = |at: usize| at == 0 || self.sent(at - 1) != self.sent(at);
        const STATES: &[&str] = &["is", "are", "was", "were", "carry", "carries", "holds"];
        let guide = at > 1 && led(at - 1) && self.is(at + 1, STATES);
        let opener = !low.ends_with("ly")
            && ((begins(at)
                && (self.low(at + 1) == "to"
                    || self.is(at + 1, STATES)
                    || self.is(at + 2, STATES)))
                || (at > 0 && begins(at - 1) && self.is(at + 1, STATES)));
        !extreme && !of && !self.sorts(at) && (first || second || rows || aim || guide || opener)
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

    /// Whether the word at `at` is an unread word that only passes because it
    /// names something.
    pub(super) fn thing(&self, at: usize, known: &[&str]) -> bool {
        let low = self.low(at);
        let free = self
            .toks
            .get(at)
            .is_some_and(|tok| !tok.used && !tok.mark && tok.num.is_none());
        free && !PLAIN.contains(&low) && !SCENE.contains(&low) && !known.contains(&low)
    }

    /// Whether a word is plain, read, or stands elsewhere in the text too, so
    /// that it brings in nothing the rest does not speak of.
    pub(super) fn shared(&self, at: usize) -> bool {
        self.toks.get(at).is_none_or(|tok| {
            tok.used
                || tok.mark
                || tok.num.is_some()
                || PLAIN.contains(&tok.low.as_str())
                || self.echoed(at)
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

    /// Whether nothing unknown stands where it could change the question: in
    /// a sentence that asks, or in a statement something was read from.
    pub(super) fn clear(&self, known: &[&str]) -> bool {
        let last = self.toks.last().map_or(0, |tok| tok.sent);
        (0..=last).all(|sent| {
            let bounds = self.bounds(sent);
            let asks = self.asking(sent);
            let read = self
                .toks
                .get(bounds.clone())
                .is_some_and(|toks| toks.iter().any(|tok| tok.used && !tok.mark));
            !(asks || read)
                || bounds
                    .into_iter()
                    .all(|at| !self.strange(at, known) || (!asks && SCENE.contains(&self.low(at))))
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
    /// Whether what stands in a stretch is told as true. "It is a myth that
    /// ...", "Ann wishes ..." take it back, and so does a word that says of
    /// another time or another thing than the one asked about.
    pub(super) fn vouched(&self, range: std::ops::Range<usize>) -> bool {
        #[rustfmt::skip]
        const TELLERS: &[&str] = &[
            "says", "said", "say", "tells", "told", "you", "us", "me", "him", "her", "them", "know",
            "knows", "known", "remember", "remembers", "recall", "recalls", "see", "sees", "saw",
            "confirms", "mentions", "fact", "clue", "hint", "so", "such", "given", "note", "is",
            "are", "shows", "report", "reports", "reported", "reveals", "announces", "announced",
            "learn", "learned", "learnt", "hear", "heard", "only", "and", "but", "also", "sure",
            "certain", "true", "established", "found", "noticed", "notices", "insists", "revealed",
        ];
        #[rustfmt::skip]
        const LEANS: &[&str] = &[
            "need", "needs", "needed", "want", "wants", "wanted", "wish", "wishes", "wished",
            "hope", "like", "likes", "try", "trying",
            "unless", "until", "claims", "swears", "thinks", "believes", "imagine", "demands",
            "asks", "requires", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday",
            "sunday",
        ];
        const AFTER: &[&str] = &[
            "the", "its", "all", "both", "their", "it", "his", "her", "a", "this",
        ];
        !range.into_iter().any(|at| {
            let free = self.toks.get(at).is_some_and(|tok| !tok.used);
            let doubt = self.low(at) == "that"
                && self.is(at + 1, AFTER)
                && at > 0
                && self.sent(at - 1) == self.sent(at)
                && !self.toks.get(at - 1).is_some_and(|tok| tok.mark)
                && !self.is(at - 1, TELLERS);
            let void = self.is(at, &["rule", "rules", "ruled"]) && self.low(at + 1) == "out";
            let past = self.low(at) == "used" && self.is(at + 1, &["to"]);
            doubt || void || past || (free && self.is(at, LEANS))
        })
    }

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

/// Whether a stretch of text has no word but plain ones and those the
/// reader knows: not even the name of a thing passes.
pub(super) fn bare(text: &str, known: &[&str]) -> bool {
    super::text::words(text).all(|word| {
        let word = word.strip_suffix("'s").unwrap_or(word);
        PLAIN.contains(&word) || known.contains(&word) || super::text::number(word).is_some()
    })
}

/// The names of people in the text as written, in lower case: words with a
/// capital inside a sentence, or at its start before a verb of having or
/// doing.
pub(super) fn people(raw: &[&str]) -> Vec<String> {
    #[rustfmt::skip]
    const DOES: &[&str] = &[
        "has", "draws", "takes", "picks", "pulls", "is", "owns", "sorts", "packs", "puts", "lays",
        "stacks", "arranges", "places",
    ];
    let mut out = Vec::new();
    for sentence in raw {
        let said: Vec<&str> = super::text::words(sentence).collect();
        for (at, word) in said.iter().enumerate() {
            let capital = word.starts_with(|c: char| c.is_ascii_uppercase());
            let does = said.get(at + 1).is_some_and(|next| DOES.contains(next));
            if capital && (at > 0 || does || word.ends_with("'s")) {
                let name = word.strip_suffix("'s").unwrap_or(word);
                out.push(name.to_ascii_lowercase());
            }
        }
    }
    out
}

/// Whether every word around what a strict reader took out of a sentence is
/// known. The marks it left behind stand for what was taken.
pub(super) fn settled(text: &str, known: &[&str]) -> bool {
    let text = text.replace('~', ",");
    let Some(mut scan) = split(&text) else {
        return false;
    };
    scan.idioms();
    (0..scan.toks.len()).all(|at| {
        let low = scan.low(at);
        // "With a bias": a thing by its form, a rule by its meaning.
        let turns = risky(low) && !super::text::loaded(low) && !known.contains(&low);
        let free = scan.toks.get(at).is_some_and(|tok| !tok.used && !tok.mark);
        !(free && turns) && (!scan.strange(at, known) || SCENE.contains(&low))
    })
}

/// Whether a stretch of text holds nothing but plain words, words the
/// reader knows and names of people and places.
pub(super) fn mere(text: &str, known: &[&str]) -> bool {
    text.trim().is_empty()
        || scan(text).is_some_and(|scan| (0..scan.toks.len()).all(|at| !scan.strange(at, known)))
}
