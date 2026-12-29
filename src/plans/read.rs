//! Reading by role instead of by sentence form. A tool searches each
//! sentence for the phrases and data it knows and crosses every find out.
//! Whatever is left may be any scene-setting word, but no number, no name
//! from the problem and no word that could state a rule.
use super::{count, Sentence};
use regex::Regex;

/// Words that can change what a problem demands. One of them left over
/// after a tool has crossed out all it understood means the tool defers.
#[rustfmt::skip]
const RULES: &[&str] = &[
    // Saying no, and exceptions.
    "no", "not", "never", "nor", "neither", "none", "nothing", "nobody", "cannot", "without",
    "except", "unless", "but", "excluding", "excluded", "barring", "hardly", "rarely", "seldom",
    "lacks", "lacking", "fails", "refuses", "impossible",
    // Conditions and hypotheticals.
    "if", "suppose", "supposing", "instead", "otherwise", "would", "were", "could", "might",
    "should", "imagine", "assume", "assuming", "pretend", "alternatively", "whereas", "however",
    "although", "though", "despite", "provided", "until", "once", "whenever", "when", "while",
    "whether", "case", "then", "now", "already", "still", "yet", "anymore", "longer",
    // How much and how many.
    "only", "each", "every", "all", "any", "both", "either", "twice", "double", "doubled",
    "doubles", "doubling", "half", "halves", "halved", "triple", "tripled", "thrice", "per",
    "times", "more", "less", "fewer", "extra", "additional", "another", "also", "plus", "minus",
    "most", "least", "again", "same", "different", "other", "others", "else", "rest",
    "remaining", "total", "altogether", "together", "combined", "average", "exactly", "minimum",
    "maximum", "limit", "limited", "limits", "unlimited", "many", "much", "few", "several",
    "some", "couple", "pair", "pairs", "dozen", "hundred", "thousand", "million", "apiece",
    // Asking: an unread question must not pass as scenery.
    "how", "what", "which", "who", "whose", "where", "why",
    // Being able, allowed or obliged.
    "must", "may", "can", "need", "needs", "needed", "require", "requires", "required",
    "allowed", "permitted", "forbidden", "banned", "prohibited", "able", "unable", "shall",
    "ought",
    // Arithmetic and money.
    "sum", "product", "difference", "multiplied", "divided", "added", "subtract", "subtracted",
    "percent", "percentage", "discount", "tax", "surcharge", "bonus", "penalty", "free",
    "rebate", "refund", "interest", "change",
    // Order and time.
    "first", "last", "second", "third", "fourth", "next", "previous", "before", "after",
    "later", "earlier", "sooner", "wait", "waits", "rest", "break", "breaks", "pause", "delay",
    "delayed", "setup", "gap", "overlap", "simultaneously", "parallel", "between", "during",
    "order", "sorted", "start", "starts", "begin", "begins", "finish", "finishes", "end",
    "ends",
    // Comparing.
    "longer", "shorter", "bigger", "larger", "smaller", "greater", "cheaper", "heavier",
    "lighter", "faster", "slower", "higher", "lower", "longest", "shortest", "biggest",
    "largest", "smallest", "greatest", "cheapest", "heaviest", "lightest", "fastest", "slowest",
    "highest", "lowest", "fewest", "best", "worst", "than", "equal", "equals",
    // Wholes and parts.
    "split", "splits", "divide", "divides", "shared", "share", "shares", "spread", "broken",
    "cut", "part", "parts", "partial", "partly", "whole", "fraction", "fractions", "fractional",
    "piece", "pieces", "portion", "repeat", "repeated", "repeats", "reuse", "reused",
    "multiple", "copies", "duplicate", "duplicates", "distinct", "unique",
    // Reply instructions must be read as such.
    "reply", "respond", "answer", "format", "json", "round", "rounded", "nearest", "express",
    "expressed", "unit", "units", "words", "spell", "spelled", "roman", "decimal", "decimals",
    "array", "object", "list",
];

/// Whether a word is a number or could state a rule.
pub(super) fn ruled(word: &str) -> bool {
    word.bytes().any(|b| b.is_ascii_digit())
        || word.ends_with("n't")
        || count(word).is_some()
        || RULES.contains(&word)
}

/// Further rule words for problems about travelling: direction, passing
/// and the states of a road or a crossing.
#[rustfmt::skip]
pub(super) const TRAVEL: &[&str] = &[
    "oneway", "directed", "direction", "directions", "backwards", "backward", "forwards",
    "reverse", "return", "returns", "returning", "back", "loop", "visit", "visits", "visiting",
    "visited", "via", "through", "pass", "passes", "passing", "avoid", "avoids", "avoiding",
    "diagonal", "diagonally", "jump", "jumps", "skip", "skips", "closed", "open", "opened",
    "reopened", "blocked", "shut", "flooded", "repaired", "usable", "west", "south", "east",
    "north", "left", "right", "up", "down", "stop", "stops", "stopping", "toll", "tolls", "fee",
    "fees", "fare", "fares", "charge", "charges", "speed", "slow", "slower", "traffic",
    "uphill", "downhill", "steep", "enter", "enters", "entered", "entering", "touch", "touches",
    "touched", "stepped", "traverse", "traversed",
];

/// Verbs that open an order to the solver, such as "Show your working".
const ORDERS: &[&str] = &[
    "please", "reply", "respond", "answer", "give", "write", "output", "return", "provide",
    "state", "type", "use", "say", "print", "enter", "supply", "report", "express", "present",
    "show", "explain", "list", "include", "add", "describe", "justify", "name", "mark", "label",
    "sort", "round", "prefix", "append", "format", "spell", "put", "do", "don't", "keep", "make",
    "begin", "start", "end", "finish", "ignore", "count", "treat", "note", "remember", "also",
    "omit", "leave", "take", "exclude", "double", "convert",
];

/// One sentence being read: the original text and a lower-case working copy
/// in which every span a tool has accounted for is crossed out.
pub(super) struct Piece<'a> {
    raw: &'a str,
    low: String,
    pub(super) question: bool,
    /// Whether the tool recognised anything in this sentence.
    pub(super) touched: bool,
    /// Rule words of the tool's own subject, on top of the general ones.
    deny: &'static [&'static str],
}

/// The groups of a match, in the original spelling.
pub(super) struct Taken<'a>(Vec<Option<&'a str>>);

impl<'a> Taken<'a> {
    pub(super) fn get(&self, group: usize) -> Option<&'a str> {
        self.0.get(group).copied().flatten()
    }
}

impl<'a> Piece<'a> {
    pub(super) fn all(sentences: &[Sentence<'a>], deny: &'static [&'static str]) -> Vec<Piece<'a>> {
        sentences
            .iter()
            .map(|sentence| Piece {
                raw: sentence.text,
                low: sentence.text.to_ascii_lowercase(),
                question: sentence.question,
                touched: false,
                deny,
            })
            .collect()
    }

    /// What is still unaccounted for; crossed-out spans read as `#`.
    pub(super) fn low(&self) -> &str {
        &self.low
    }

    pub(super) fn has(&self, pattern: &Regex) -> bool {
        pattern.is_match(&self.low)
    }

    pub(super) fn cross(&mut self, range: std::ops::Range<usize>) {
        if self.low.get(range.clone()).is_some() {
            let blank = "#".repeat(range.len());
            self.low.replace_range(range, &blank);
            self.touched = true;
        }
    }

    pub(super) fn cross_all(&mut self) {
        self.cross(0..self.low.len());
    }

    /// Whether a match took in a rule word through a slot meant for any
    /// plain noun: the pattern, tried from `from`, matches as well with a
    /// made-up word in its place. Such a match is void.
    pub(super) fn swallowed(
        &self,
        pattern: &Regex,
        from: usize,
        range: std::ops::Range<usize>,
    ) -> bool {
        let Some(text) = self.low.get(range.clone()) else {
            return false;
        };
        let mut at = range.start;
        for word in text.split(|c: char| !(c.is_ascii_alphabetic() || c == '\'')) {
            let start = at;
            at += word.len() + 1;
            let rule = RULES.contains(&word)
                || word.ends_with("n't")
                || count(word).is_some()
                || self.deny.contains(&word);
            if word.is_empty() || !rule {
                continue;
            }
            let (Some(before), Some(after)) =
                (self.low.get(..start), self.low.get(start + word.len()..))
            else {
                return true;
            };
            let trial = [before, &"q".repeat(word.len()), after].concat();
            let again = trial.get(from..).and_then(|rest| pattern.find(rest));
            if again.is_some_and(|m| from + m.start() == range.start && from + m.end() > start) {
                return true;
            }
        }
        false
    }

    /// The first match of the pattern at or after `from`: crossed out and
    /// returned with the offset just past it.
    pub(super) fn take_from(&mut self, pattern: &Regex, from: usize) -> Option<(Taken<'a>, usize)> {
        self.take_at(pattern, from, true)
    }

    /// As `take_from`; `strict` voids a match that swallowed a rule word.
    fn take_at(
        &mut self,
        pattern: &Regex,
        from: usize,
        strict: bool,
    ) -> Option<(Taken<'a>, usize)> {
        let rest = self.low.get(from..)?;
        let found = pattern.captures(rest)?;
        let all = found.get(0)?;
        if strict && self.swallowed(pattern, from, from + all.start()..from + all.end()) {
            return None;
        }
        let raw = self.raw;
        let groups = (0..found.len())
            .map(|group| {
                let m = found.get(group)?;
                raw.get(from + m.start()..from + m.end())
            })
            .collect();
        let range = from + all.start()..from + all.end();
        let end = range.end;
        self.cross(range);
        Some((Taken(groups), end))
    }

    /// Every match, left to right, that `accept` agrees to: crossed out
    /// and returned. The others stay where they are.
    pub(super) fn take_where(
        &mut self,
        pattern: &Regex,
        accept: impl Fn(&Taken<'a>) -> bool,
    ) -> Vec<Taken<'a>> {
        let mut out = Vec::new();
        let mut from = 0;
        while out.len() < 64 {
            let Some(found) = self.low.get(from..).and_then(|rest| pattern.captures(rest)) else {
                break;
            };
            let Some(all) = found.get(0) else {
                break;
            };
            let range = from + all.start()..from + all.end();
            let raw = self.raw;
            let taken = Taken(
                (0..found.len())
                    .map(|group| {
                        let m = found.get(group)?;
                        raw.get(from + m.start()..from + m.end())
                    })
                    .collect(),
            );
            let sound = accept(&taken) && !self.swallowed(pattern, from, range.clone());
            from = range.end.max(from + 1);
            if sound {
                self.cross(range);
                out.push(taken);
            }
        }
        out
    }

    pub(super) fn take(&mut self, pattern: &Regex) -> Option<Taken<'a>> {
        self.take_from(pattern, 0).map(|(taken, _)| taken)
    }

    pub(super) fn eat(&mut self, pattern: &Regex) -> bool {
        self.take(pattern).is_some()
    }

    /// Crosses out every match and says how many there were.
    pub(super) fn eat_all(&mut self, pattern: &Regex) -> usize {
        let mut eaten = 0;
        while eaten < 64 && self.eat(pattern) {
            eaten += 1;
        }
        eaten
    }

    /// The words still standing, with their offsets.
    pub(super) fn words(&self) -> Vec<(usize, &str)> {
        let mut out = Vec::new();
        let mut start = None;
        for (at, byte) in self.low.bytes().chain(std::iter::once(b' ')).enumerate() {
            let inside = byte.is_ascii_alphanumeric() || byte == b'\'';
            match (inside, start) {
                (true, None) => start = Some(at),
                (false, Some(from)) => {
                    if let Some(word) = self.low.get(from..at) {
                        out.push((from, word));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        out
    }

    /// The original spelling of a span.
    pub(super) fn original(&self, range: std::ops::Range<usize>) -> &'a str {
        self.raw.get(range).unwrap_or("")
    }

    /// The original spelling of a word found by `words`.
    pub(super) fn spelt(&self, at: usize, word: &str) -> &'a str {
        self.raw.get(at..at + word.len()).unwrap_or("")
    }

    /// Stated counts still standing ("all nine reels"): each is crossed out
    /// and returned with the few words after it, where its noun is.
    pub(super) fn counts(&mut self) -> Vec<(usize, Vec<String>)> {
        let words: Vec<(usize, String)> = self
            .words()
            .into_iter()
            .map(|(at, word)| (at, word.to_string()))
            .collect();
        let mut out = Vec::new();
        for (index, (at, word)) in words.iter().enumerate() {
            let Some(value) = count(word) else {
                continue;
            };
            let after = words
                .iter()
                .skip(index + 1)
                .take(3)
                .map(|(_, next)| next.clone())
                .collect();
            out.push((value, after));
            self.cross(*at..*at + word.len());
        }
        out
    }

    /// Whether nothing left over is a number or could state a rule. A
    /// sentence the tool found nothing in gets no allowance at all.
    pub(super) fn clean(&self, allow: &[&str]) -> bool {
        let allow = if self.touched { allow } else { &[] };
        // An order that no tool read may ask for anything.
        let first = self.low.split([' ', ',']).next().unwrap_or("");
        if ORDERS.contains(&first) {
            return false;
        }
        self.words().into_iter().all(|(_, word)| {
            !word.bytes().any(|b| b.is_ascii_digit())
                && (allow.contains(&word) || !(ruled(word) || self.deny.contains(&word)))
        })
    }

    /// Whether every word left over belongs to one of the given lists.
    pub(super) fn within(&self, lists: &[&[&str]]) -> bool {
        self.words()
            .into_iter()
            .all(|(_, word)| lists.iter().any(|list| list.contains(&word)))
    }

    /// Whether a name from the problem is still standing. A lone capital
    /// "A" before an ordinary word is the article, not a name.
    pub(super) fn mentions(&self, names: &[String]) -> bool {
        let words = self.words();
        words.iter().enumerate().any(|(index, (at, word))| {
            let spelt = self.spelt(*at, word);
            if !names.iter().any(|name| name == spelt) {
                return false;
            }
            // Only the first word of a clause is capitalised as an article.
            let leads = at
                .checked_sub(2)
                .and_then(|before| self.raw.get(before..*at))
                .is_none_or(|before| [": ", "; "].contains(&before));
            let article = spelt == "A"
                && leads
                && words.get(index + 1).is_some_and(|(next_at, next)| {
                    *next_at == at + 2
                        && next.len() > 1
                        && self
                            .spelt(*next_at, next)
                            .starts_with(|c: char| c.is_ascii_lowercase())
                        && !["and", "or", "to"].contains(next)
                });
            !article
        })
    }
}

/// What a reply instruction asks for.
pub(super) enum Reply {
    Digits,
    /// A JSON object with these keys, in the order the question gives them.
    Keys(Vec<String>),
}

#[rustfmt::skip]
const REPLY_WORDS: &[&str] = &[
    "please", "reply", "respond", "answer", "give", "write", "output", "return", "provide",
    "state", "type", "use", "say", "print", "enter", "supply", "report", "express", "present",
    "with", "in", "as", "by", "using", "only", "just", "simply", "the", "a", "an", "one",
    "single", "final", "whole", "bare", "plain", "alone", "your", "me", "is", "should", "be",
    "must", "to", "and", "it", "that", "value", "result", "exactly", "nothing", "else", "but",
    "of", "form", "itself", "on", "its", "own", "numeric", "numerical", "number",
];
const DIGIT_WORDS: &[&str] = &["digits", "digit", "number", "integer", "numeral", "figure"];
#[rustfmt::skip]
const OBJECT_WORDS: &[&str] = &[
    "json", "object", "keys", "key", "named", "called", "has", "having", "have", "each", "both",
    "values", "integers", "integer", "numbers", "whose", "are", "two", "these", "following",
    "containing", "contains", "fields", "field", "this", "order", "labelled", "labeled", "them",
    "their", "for", "being", "holding", "holds", "digits",
];

/// Whether the sentence has the build of an instruction about the reply.
pub(super) fn instructs(piece: &Piece) -> bool {
    let low = piece.low();
    !piece.question
        && (low.contains("json")
            || (low.split(' ').count() <= 4
                && low.split(' ').any(|word| DIGIT_WORDS.contains(&word)))
            || re!(r"^(?:please )?(?:just |only |simply )?(?:reply|respond|answer|give|write|output|return|provide|state|type|use|say|print|enter|supply|report|express|present|your (?:answer|reply)|the (?:answer|reply|output))\b")
                .is_match(low))
}

/// "no units", "without any other text" and the like add nothing.
pub(super) fn eat_bare(piece: &mut Piece) {
    piece.eat_all(re!(
        r"(?:,|;| and| -)? ?\b(?:no|without|with no|nothing but|and no)(?: any| other| extra| further)* (?:units?|words?|text|explanations?|punctuation|commentary|comments?|spaces|working|labels?|prose)\b"
    ));
}

/// Reads a sentence as an instruction to reply with a bare number or with
/// a JSON object of whole numbers. Every word must belong to such an
/// instruction; `extra` are words of the problem that it may mention.
pub(super) fn reply(piece: &mut Piece, extra: &[&str]) -> Option<Reply> {
    if !instructs(piece) {
        return None;
    }
    let low = piece.low().to_string();
    let found = if low.contains("json") {
        let mut keys: Vec<String> = Vec::new();
        let mut trial = Piece {
            raw: piece.raw,
            low,
            question: false,
            touched: true,
            deny: &[],
        };
        // A key may be any word, rule words included.
        while let Some((key, _)) = trial.take_at(re!(r#""([a-z_][a-z0-9_]{0,23})""#), 0, false) {
            let key = key.get(1)?.to_string();
            if keys.contains(&key) || keys.len() >= 6 {
                return None;
            }
            keys.push(key);
        }
        eat_bare(&mut trial);
        let object = trial.has(re!(r"\bobject\b")) && !trial.has(re!(r"\barray\b|\blist\b"));
        if !object || keys.len() < 2 || !trial.within(&[REPLY_WORDS, OBJECT_WORDS]) {
            return None;
        }
        Reply::Keys(keys)
    } else {
        let mut trial = Piece {
            raw: piece.raw,
            low,
            question: false,
            touched: true,
            deny: &[],
        };
        eat_bare(&mut trial);
        let kind = trial
            .words()
            .iter()
            .any(|(_, word)| DIGIT_WORDS.contains(word));
        if !kind || !trial.within(&[REPLY_WORDS, DIGIT_WORDS, extra]) {
            return None;
        }
        Reply::Digits
    };
    piece.cross_all();
    Some(found)
}

/// "that one must walk": an impersonal "one" is not a count.
pub(super) fn eat_impersonal(piece: &mut Piece) {
    piece.eat_all(re!(
        r"\b(?:that |so that |it is enough that )?(?:one|you|we|a person|a traveller) (?:must|can|could|may|has to|have to|needs? to)\b"
    ));
}

/// Units stated as "in km" or "in thousands of crowns". Each is crossed
/// out and returned; "in" before an ordinary word is left alone.
pub(super) fn units_after_in(piece: &mut Piece) -> Vec<String> {
    const PLAIN: [&str; 30] = [
        "the", "a", "an", "this", "that", "these", "those", "any", "all", "total", "order",
        "which", "turn", "full", "one", "each", "such", "it", "place", "case", "use", "fact",
        "addition", "other", "every", "its", "their", "some", "both", "either",
    ];
    let pattern = re!(
        r"\bin ((?:thousands|hundreds|tens|millions|dozens|units|multiples) of [a-z]+|[a-z]+)\b"
    );
    let mut out = Vec::new();
    let mut from = 0;
    for _ in 0..16 {
        let Some(rest) = piece.low().get(from..) else {
            break;
        };
        let Some(found) = pattern.captures(rest) else {
            break;
        };
        let (Some(all), Some(unit)) = (found.get(0), found.get(1)) else {
            break;
        };
        let range = from + all.start()..from + all.end();
        let unit = unit.as_str().to_string();
        from = range.end;
        // "in half miles" names no unit: the rule word stays standing.
        if !PLAIN.contains(&unit.as_str()) && !unit.split(' ').any(ruled) {
            piece.cross(range);
            out.push(unit);
        }
    }
    out
}

/// Whether two unit phrases name the same unit, up to a plural ending.
pub(super) fn same_unit(a: &str, b: &str) -> bool {
    match (a.rsplit_once(' '), b.rsplit_once(' ')) {
        (Some((scale_a, a)), Some((scale_b, b))) => scale_a == scale_b && super::same_noun(a, b),
        (None, None) => super::same_noun(a, b),
        _ => false,
    }
}
