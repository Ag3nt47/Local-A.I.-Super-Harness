//! A loose view of a question: its words and numbers in reading order, with
//! layout such as bullets, numbered lines and labels folded away. A reader
//! picks out the data it needs, marks what it used and then checks that
//! nothing risky was left unread.
use super::layout::flat;
use super::text::{loaded, number, plural, Reply};

#[derive(Clone)]
pub(super) struct Tok {
    /// The word in lower case; punctuation stands as itself.
    pub(super) low: String,
    /// The word as written, for letters that stand for digits.
    pub(super) raw: String,
    pub(super) num: Option<u64>,
    /// A group size named by a plural: "sevens", "9s", "dozens".
    pub(super) group: Option<u64>,
    /// Punctuation rather than a word.
    pub(super) mark: bool,
    /// Which sentence the word stands in.
    pub(super) sent: usize,
    pub(super) used: bool,
}

#[derive(Default, Clone)]
pub(super) struct Scan {
    pub(super) toks: Vec<Tok>,
    pub(super) reply: Option<Reply>,
}

/// Words that deny what follows.
pub(super) const DENIALS: &[&str] = &[
    "not", "no", "never", "cannot", "neither", "nor", "without", "none", "nothing", "non",
    "nowhere", "nobody",
];

/// Words that join two clauses.
const JOINERS: &[&str] = &[
    "and", "but", "yet", "while", "whereas", "though", "although", "whilst",
];

/// Whether digits with commas are one number: "1,400" but not "5,3,6".
fn grouped(word: &str) -> bool {
    re!(r"^\d{1,3}(?:,\d{3})+$").is_match(word)
}

impl Scan {
    fn word(&mut self, raw: &str, sent: usize) {
        if raw.is_empty() {
            return;
        }
        let mut low = raw.to_ascii_lowercase();
        // "what's", "I'd", "Sam's": the ending carries no meaning here.
        if !low.ends_with("n't") {
            for ending in ["'s", "'d", "'m", "'ve", "'ll", "'re", "'"] {
                if let Some(stem) = low.strip_suffix(ending) {
                    low = stem.to_string();
                    break;
                }
            }
        }
        let low = low.trim_start_matches('\'').to_string();
        if low.is_empty() {
            return;
        }
        let num = number(&low);
        let group = if low == "dozens" {
            Some(12)
        } else {
            let digits = low.strip_suffix('s').filter(|stem| {
                !stem.is_empty() && stem.len() <= 6 && stem.bytes().all(|c| c.is_ascii_digit())
            });
            match digits {
                Some(digits) => digits.parse().ok().filter(|n| *n >= 2),
                None => plural(&low),
            }
        };
        self.toks.push(Tok {
            low,
            raw: raw.to_string(),
            num,
            group,
            mark: false,
            sent,
            used: false,
        });
    }

    fn mark(&mut self, mark: &str, sent: usize) {
        self.toks.push(Tok {
            low: mark.to_string(),
            raw: mark.to_string(),
            num: None,
            group: None,
            mark: true,
            sent,
            used: false,
        });
    }

    pub(super) fn low(&self, at: usize) -> &str {
        self.toks.get(at).map_or("", |tok| tok.low.as_str())
    }

    pub(super) fn is(&self, at: usize, words: &[&str]) -> bool {
        self.toks
            .get(at)
            .is_some_and(|tok| words.contains(&tok.low.as_str()))
    }

    /// Whether the words stand at this place one after another.
    pub(super) fn seq(&self, at: usize, words: &[&str]) -> bool {
        let sent = self.sent(at);
        words
            .iter()
            .enumerate()
            .all(|(k, word)| self.low(at + k) == *word && self.sent(at + k) == sent)
    }

    /// The number at this place, unless a reader has used it already.
    pub(super) fn num(&self, at: usize) -> Option<u64> {
        self.toks
            .get(at)
            .filter(|tok| !tok.used)
            .and_then(|tok| tok.num)
    }

    pub(super) fn sent(&self, at: usize) -> usize {
        self.toks.get(at).map_or(usize::MAX, |tok| tok.sent)
    }

    pub(super) fn take(&mut self, at: usize) {
        if let Some(tok) = self.toks.get_mut(at) {
            tok.used = true;
        }
    }

    pub(super) fn take_all(&mut self, range: std::ops::Range<usize>) {
        for at in range {
            self.take(at);
        }
    }

    /// Mark every unused occurrence of these words as read.
    pub(super) fn take_words(&mut self, words: &[&str]) {
        for tok in &mut self.toks {
            if words.contains(&tok.low.as_str()) {
                tok.used = true;
            }
        }
    }

    pub(super) fn has(&self, words: &[&str]) -> bool {
        self.toks
            .iter()
            .any(|tok| words.contains(&tok.low.as_str()))
    }

    pub(super) fn find(&self, words: &[&str]) -> Option<usize> {
        (0..self.toks.len()).find(|at| self.seq(*at, words))
    }

    fn edge(&self, at: usize) -> bool {
        self.toks
            .get(at)
            .is_none_or(|tok| tok.mark || JOINERS.contains(&tok.low.as_str()))
    }

    /// Where the clause that holds this place begins.
    pub(super) fn back(&self, at: usize) -> usize {
        let mut start = at;
        while start > 0 && !self.edge(start - 1) && self.sent(start - 1) == self.sent(at) {
            start -= 1;
        }
        start
    }

    /// Where the clause that holds this place ends.
    pub(super) fn fore(&self, at: usize) -> usize {
        let mut end = at + 1;
        while end < self.toks.len() && !self.edge(end) && self.sent(end) == self.sent(at) {
            end += 1;
        }
        end.min(self.toks.len())
    }

    /// The first and one past the last word of a sentence.
    pub(super) fn bounds(&self, sent: usize) -> std::ops::Range<usize> {
        let start = self
            .toks
            .iter()
            .position(|tok| tok.sent == sent)
            .unwrap_or(0);
        let len = self.toks.iter().filter(|tok| tok.sent == sent).count();
        start..start + len
    }

    /// The places in a stretch that hold a word of denial no reader has
    /// used yet: one denial denies one thing.
    pub(super) fn denials(&self, range: std::ops::Range<usize>) -> Vec<usize> {
        range
            .filter(|at| {
                let low = self.low(*at);
                let free = self.toks.get(*at).is_some_and(|tok| !tok.used);
                free && (DENIALS.contains(&low) || low.ends_with("n't"))
            })
            .collect()
    }

    /// Whether everything a reader left unread is harmless: no number and
    /// no risky word other than the ones the reader expects.
    pub(super) fn idle(&self, allowed: &[&str]) -> bool {
        self.toks
            .iter()
            .enumerate()
            .all(|(at, tok)| self.harmless(at, tok, allowed))
            && !self.strays()
            && !self.torn()
            && self.clear(allowed)
            && !self.docked()
    }

    /// Whether a sentence asks for something: a question, or an order
    /// such as "Find the code."
    pub(super) fn asking(&self, sent: usize) -> bool {
        #[rustfmt::skip]
        const ORDERS: &[&str] = &[
            "find", "determine", "calculate", "compute", "identify", "state", "work", "figure",
            "count", "restore", "recover", "name", "tell", "fill", "reconstruct", "complete",
            "deduce", "evaluate", "?", "how", "please",
        ];
        // "Count the ways" asks, "the digits count for six" does not.
        const NOUNS: &[&str] = &["state", "work", "figure", "count", "name", "complete"];
        const LEADS: &[&str] = &[
            "to", "please", "and", "then", "you", "now", "must", "can", "could", "should", "just",
        ];
        let bounds = self.bounds(sent);
        let start = bounds.start;
        let leads = |at: usize| {
            at == start
                || (at > 1 && self.seq(at - 2, &["give", "the", "complete"]))
                || self.is(at - 1, LEADS)
                || self.toks.get(at - 1).is_some_and(|tok| tok.mark)
        };
        bounds.clone().any(|at| {
            self.is(at, ORDERS)
                && !self.seq(at, &["find", "out"])
                && (!self.is(at, NOUNS) || leads(at))
        })
    }

    /// Whether everything asked for is one of these things. A question
    /// about anything else is not the one a reader answers.
    pub(super) fn asks_about(&self, things: &[&str]) -> bool {
        let last = self.toks.last().map_or(0, |tok| tok.sent);
        (0..=last).filter(|sent| self.asking(*sent)).all(|sent| {
            let mut words = self.toks.iter().filter(|tok| tok.sent == sent);
            words
                .any(|tok| things.contains(&tok.low.as_str()) || things.contains(&tok.raw.as_str()))
        })
    }

    fn harmless(&self, at: usize, tok: &Tok, allowed: &[&str]) -> bool {
        // Words that join statements or ask, and state nothing themselves.
        #[rustfmt::skip]
        const JOINS: &[&str] = &[
            "also", "now", "then", "still", "yet", "however", "moreover", "furthermore", "though",
            "although", "meanwhile", "can", "could", "would", "should", "must", "need", "needs",
            "whose", "which", "what", "who", "ones", "suppose", "supposing", "required", "were",
        ];
        // "You are given", "we are told": the passive that opens a question.
        const PASSIVE: &[&str] = &["are", "is", "am", "be", "been", "were", "was"];
        const PEOPLE: &[&str] = &["she", "he", "they", "i", "we", "you"];
        let low = tok.low.as_str();
        let next = self.low(at + 1);
        let before = if at > 0 { self.low(at - 1) } else { "" };
        // "Vera left hints", but not "3 are left", "left over", "left of".
        let leaves = low == "left"
            && !matches!(next, "over" | "of" | "hand" | "side" | "to" | "most" | "")
            && !matches!(
                before,
                "the" | "are" | "is" | "were" | "be" | "been" | "has" | "have" | ""
            )
            && self
                .toks
                .get(at - 1)
                .is_some_and(|tok| tok.num.is_none() && !tok.mark);
        // "Before she died", "after rolling": when, not where.
        let when =
            matches!(low, "before" | "after") && (PEOPLE.contains(&next) || next.ends_with("ing"));
        // "Once finished": when, not how often.
        let then = low == "once"
            && (next.ends_with("ed") || PEOPLE.contains(&next) || next == "it")
            && !matches!(
                before,
                "exactly" | "only" | "than" | "least" | "most" | "just" | "appears" | "occurs"
            );
        tok.used
            || tok.mark
            || allowed.contains(&low)
            || JOINS.contains(&low)
            || (low == "but" && self.joins(at))
            || (matches!(low, "about" | "below" | "above")
                && self.toks.get(at + 1).is_none_or(|next| next.num.is_none()))
            || (low == "given" && at > 0 && self.is(at - 1, PASSIVE))
            || (low == "mean" && at > 0 && self.is(at - 1, &["i", "we", "you"]))
            || leaves
            || when
            || then
            || low == "one"
            || (low != "one" && !risky(low))
    }

    /// Whether a "but" only joins two statements. "All but one" and "every
    /// digit but the last" take something away instead.
    fn joins(&self, at: usize) -> bool {
        #[rustfmt::skip]
        const WHOLES: &[&str] = &[
            "all", "every", "each", "none", "no", "nothing", "any", "anything", "everything",
            "anyone", "everyone", "nobody", "last", "next", "first",
        ];
        self.low(at + 1) != "for" && !(self.back(at)..at).any(|i| self.is(i, WHOLES))
    }
}

/// A word that may change what a question means: one of the loaded words,
/// or the plural of one.
pub(super) fn risky(word: &str) -> bool {
    #[rustfmt::skip]
    const STEMS: &[&str] = &[
        "discard", "exclud", "remov", "omit", "skip", "ignor", "reject", "delet", "eliminat",
        "subtract", "multipl", "divid", "divis", "replac", "identical", "circ", "rotat", "revers",
        "probab", "percent", "averag", "increas", "decreas", "differ", "equal", "repeat",
    ];
    #[rustfmt::skip]
    const MORE: &[&str] = &[
        "away", "aside", "cross", "throw", "minimum", "clockwise", "anticlockwise", "table",
        "except", "save", "barring", "unlike", "prime", "primes", "composite", "factorial",
        "infinite", "forever", "unlimited", "tie", "tied", "glued", "fixed", "ends", "edge",
        "edges", "corner", "corners", "centre", "center", "ordered", "unordered", "sorted",
        "larger", "smaller", "biggest", "tallest", "shortest", "oldest", "youngest", "heavier",
        "lighter", "doubles", "triples", "quadruple", "upper", "front", "rear", "head", "tail",
        "free", "devoid", "absent", "nowhere", "lacked", "avoiding", "root", "roots", "logarithm",
        "hide", "hides", "hidden", "hiding", "fail", "fails", "failed", "failing", "miss", "misses",
        "missed", "guess", "guesses", "guessed", "bets", "hopes", "hoped", "predicts", "predicted",
        "suspects", "wrong", "wrongly", "false", "falsely", "mistake", "mistaken", "bottom",
        "underside", "complement",
        // Doubt, denial and dislike turn a statement round.
        "doubt", "doubts", "doubted", "deny", "denies", "denied", "dispute", "disputes",
        "disputed", "disbelieves", "contradicts", "disagrees", "rumour", "rumor", "illegal",
        "unlawful", "oppose", "opposes", "opposed", "object", "objects", "objection", "protests",
        "detests", "loathes", "bans", "ban", "impossible", "incompatible",
        // A lean in what should be chance.
        "bias", "preference", "prefers", "favour", "favours", "favor", "favors", "favourite",
        "favorite", "favourites", "favorites", "tendency", "deliberate", "deliberately",
        "carefully", "easier", "harder",
        // Another time or another place.
        "yesterday", "tomorrow", "previously", "formerly", "elsewhere", "ago", "earlier",
        "successor", "predecessor",
    ];
    // "Unpainted", "unsold": the reverse of a word, so a reader that passed
    // over it would count the wrong side.
    #[rustfmt::skip]
    const PLAIN: &[&str] = &[
        "under", "until", "unit", "units", "union", "uniform", "universe", "university", "uncle",
        "understand", "understood", "unknown", "unbiased", "unusual", "unreadable", "undo",
        "unload", "unloaded",
    ];
    let reverse = word.len() > 4 && word.starts_with("un") && !PLAIN.contains(&word);
    reverse
        || loaded(word)
        || word
            .strip_suffix('s')
            .is_some_and(|one| one.len() > 2 && loaded(one))
        || MORE.contains(&word)
        || STEMS.iter().any(|stem| word.starts_with(stem))
}

/// The words of a text in reading order. `None` when there are too many.
pub(super) fn split(task: &str) -> Option<Scan> {
    let text = flat(task);
    let mut out = Scan::default();
    let mut sent = 0;
    let chunks: Vec<&str> = text.split_whitespace().collect();
    for (place, &chunk) in chunks.iter().enumerate() {
        if chunk.contains("...") {
            out.mark("...", sent);
            if chunk.ends_with(',') {
                out.mark(",", sent);
            }
            continue;
        }
        if chunk.bytes().all(|c| c == b'-') {
            // Between two figures a dash is a minus sign or a span, never a
            // pause: a comma there would lose the sign.
            let figure = |chunk: Option<&&str>, last: bool| {
                chunk.is_some_and(|chunk| {
                    let inner = chunk.trim_matches(['(', ')']);
                    let mut chars = inner.chars();
                    let edge = if last {
                        chars.next_back()
                    } else {
                        chars.next()
                    };
                    edge.is_some_and(|c| c.is_ascii_digit())
                })
            };
            let before = place.checked_sub(1).and_then(|at| chunks.get(at));
            if chunk.len() == 1 && figure(before, true) && figure(chunks.get(place + 1), false) {
                out.word("-", sent);
            } else {
                out.mark(",", sent);
            }
            continue;
        }
        let mut body = chunk;
        while let Some(rest) = body.strip_prefix(['(', '"', '\'', '{', '[']) {
            if body.starts_with('(') {
                out.mark("(", sent);
            }
            body = rest;
        }
        let mut closers = Vec::new();
        let mut ends = false;
        while let Some(rest) =
            body.strip_suffix(['.', '!', '?', ',', ';', ':', ')', '"', '\'', '}', ']'])
        {
            match body.chars().next_back() {
                Some('.' | '!') => ends = true,
                Some('?') => {
                    ends = true;
                    closers.push("?");
                }
                Some(',') => closers.push(","),
                Some(';') => closers.push(";"),
                Some(':') => closers.push(":"),
                Some(')') => closers.push(")"),
                _ => {}
            }
            body = rest;
        }
        let short = body.to_ascii_lowercase();
        if matches!(short.as_str(), "e.g" | "i.e" | "eg" | "ie" | "etc" | "vs") {
            // An abbreviation's full stop does not end the sentence.
            ends = false;
            out.word(&short.replace('.', ""), sent);
        } else if grouped(body)
            || !body.contains([',', '-'])
            || body.contains(['^', '/'])
            || body.starts_with('-')
            || body.ends_with('-')
        {
            out.word(body, sent);
        } else {
            // "four-digit" is two words, "5,3" two numbers.
            let comma = body.contains(',');
            let mut first = true;
            for piece in body.split([',', '-']) {
                if !first && comma {
                    out.mark(",", sent);
                } else if !first && piece.bytes().all(|c| c.is_ascii_digit()) {
                    out.word("-", sent);
                }
                out.word(piece, sent);
                first = false;
            }
        }
        for closer in closers.iter().rev() {
            out.mark(closer, sent);
        }
        if ends {
            sent += 1;
        }
        if out.toks.len() > 700 {
            return None;
        }
    }
    Some(out)
}

/// Read a question into words. `None` for text no loose reader should
/// touch: too long, or asking for a form of reply none of them writes.
pub(super) fn scan(task: &str) -> Option<Scan> {
    #[rustfmt::skip]
    const FORMS: &[&str] = &[
        "words", "spelled", "spelt", "roman", "binary", "hexadecimal", "hex", "octal", "json",
        "array", "sorted", "percent", "percentage", "rounded", "scientific",
        "decimal", "decimals", "mixed", "approximately", "approximate", "estimate", "base",
    ];
    let mut out = split(task)?;
    out.idioms();
    // A form of reply no reader here writes, unless it is only ruled out.
    for at in 0..out.toks.len() {
        // "Sorted into trays": what is done with the things.
        let piles = out.low(at) == "sorted"
            && out.is(at + 1, &["into", "in", "by"])
            && (at + 2..at + 6).any(|i| out.num(i).is_some());
        if !piles
            && FORMS.contains(&out.low(at))
            && out.denials(at.saturating_sub(4)..at).is_empty()
        {
            return None;
        }
    }
    out.peel()?;
    (!out.toks.is_empty()).then_some(out)
}
