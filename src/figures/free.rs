//! Reading a question by the roles of its parts rather than by whole
//! sentence forms. A reader strikes out every part it understands; what is
//! left over must be harmless filler: no number, no word that states a rule,
//! a condition or a change, and no name the reader should have accounted for.
use super::*;

/// One question read loosely: statements, the question and the reply form.
/// Number words are already digits.
pub(super) struct Loose {
    pub(super) facts: Vec<String>,
    pub(super) ask: String,
    pub(super) form: Form,
}

// Words that carry meaning a reader must account for. One of these left in
// the residue means some rule, change or condition was not understood.
// Words that make a statement uncertain, negated or supposed. Nothing may
// be read from a statement that leaves one of them unexplained.
const UNSURE: &[&str] = &[
    // negation and exception
    "not",
    "no",
    "never",
    "none",
    "neither",
    "nor",
    "without",
    "except",
    "excluding",
    "exclude",
    "unless",
    "cannot",
    "nothing",
    "nobody",
    "apart",
    "aside",
    "besides",
    "barring",
    "ignoring",
    "ignore",
    // condition and supposition
    "if",
    "whether",
    "would",
    "could",
    "should",
    "might",
    "may",
    "suppose",
    "supposing",
    "imagine",
    "instead",
    "otherwise",
    "else",
    "provided",
    "pretend",
    "had",
    // vagueness
    "about",
    "around",
    "roughly",
    "approximately",
    "nearly",
    "almost",
    "approx",
    "some",
    "several",
    "few",
    "many",
    "couple",
    "dozen",
    "dozens",
    "most",
    "least",
    "estimated",
    "estimate",
    "maybe",
    "perhaps",
    "probably",
    "usually",
    "typically",
    "sometimes",
    "often",
    "generally",
    "normally",
    "occasionally",
    "rarely",
    "seldom",
    "supposedly",
    "allegedly",
    "likely",
    "unlikely",
    "possibly",
    "potentially",
    "hypothetically",
];

/// True for a word of doubt, negation or supposition.
pub(super) fn unsure(word: &str) -> bool {
    UNSURE.contains(&word)
}

const DANGER: &[&str] = &[
    // comparison and arithmetic
    "more",
    "less",
    "fewer",
    "than",
    "twice",
    "double",
    "doubled",
    "doubles",
    "doubling",
    "triple",
    "tripled",
    "triples",
    "thrice",
    "half",
    "halved",
    "halve",
    "halves",
    "quarter",
    "quarters",
    "third",
    "thirds",
    "times",
    "multiple",
    "multiples",
    "multiplied",
    "multiply",
    "divided",
    "divide",
    "per",
    "each",
    "every",
    "both",
    "either",
    "another",
    "other",
    "others",
    "extra",
    "additional",
    "further",
    "again",
    "remaining",
    "remainder",
    "rest",
    "left",
    "leftover",
    "also",
    "only",
    "average",
    "mean",
    "median",
    "total",
    "altogether",
    "together",
    "combined",
    "overall",
    "sum",
    "difference",
    "product",
    "exceed",
    "exceeds",
    "exceeded",
    "outnumber",
    "outnumbers",
    "outnumbered",
    "equal",
    "equals",
    "equally",
    "same",
    "plus",
    "minus",
    "add",
    "adds",
    "added",
    "adding",
    "subtract",
    "subtracts",
    "subtracted",
    "increase",
    "increases",
    "increased",
    "decrease",
    "decreases",
    "decreased",
    "reduce",
    "reduces",
    "reduced",
    "raised",
    "lowered",
    "above",
    "below",
    "over",
    "under",
    "beyond",
    "within",
    "between",
    "maximum",
    "minimum",
    "max",
    "min",
    "largest",
    "smallest",
    "biggest",
    "greatest",
    "highest",
    "lowest",
    "hundred",
    "thousand",
    "million",
    "single",
    "pair",
    "zero",
    "once",
    "squared",
    "square",
    "cube",
    "cubed",
    "root",
    "percent",
    "percentage",
    "fraction",
    "ratio",
    "proportion",
    "rate",
    "share",
    // changes to the story
    "discount",
    "discounted",
    "tax",
    "taxes",
    "fee",
    "fees",
    "bonus",
    "refund",
    "refunded",
    "refunds",
    "return",
    "returns",
    "returned",
    "back",
    "lost",
    "stolen",
    "broken",
    "damaged",
    "missing",
    "unsold",
    "free",
    "complimentary",
    "toll",
    "tolls",
    "tip",
    "surcharge",
    "rebate",
    "commission",
    "deposit",
    "spare",
    "empty",
    "void",
    "cancelled",
    "canceled",
    "wasted",
    "spilled",
    "spilt",
    "spills",
    "leaked",
    "leaks",
    "evaporate",
    "evaporates",
    "evaporated",
    "profit",
    "loss",
    "expenses",
    "net",
    "round",
    "rounded",
    "rounding",
    "repeat",
    "repeated",
    "repeats",
    "swap",
    "swapped",
    "reversed",
    "reverse",
    "changed",
    "changes",
    "change",
    "rise",
    "rises",
    "rose",
    "risen",
    "fall",
    "falls",
    "fell",
    "fallen",
    "gain",
    "gains",
    "gained",
    "grow",
    "grows",
    "grew",
    "shrink",
    "shrinks",
    "shrank",
    "differ",
    "differs",
    "or",
    "versus",
    "compared",
    "skip",
    "skips",
    "skipped",
    "ignored",
    "omit",
    "omitted",
    "excluded",
    "waived",
    "exempt",
    "assume",
    "assumed",
    "assuming",
    "approximate",
    "approximately",
    "delayed",
    "paused",
    "apply",
    "applies",
    "applied",
    // time and order
    "before",
    "after",
    "until",
    "later",
    "earlier",
    "yesterday",
    "tomorrow",
    "next",
    "last",
    "previous",
    "previously",
    "initially",
    "originally",
    "formerly",
    "already",
    "yet",
    "still",
    "anymore",
    "since",
    "meanwhile",
    "first",
    "second",
    "fourth",
    "fifth",
    "sixth",
    "start",
    "end",
    "one",
    "will",
    // intention rather than fact
    "hoped",
    "hope",
    "hopes",
    "expected",
    "expects",
    "planned",
    "plans",
    "target",
    "goal",
    "wanted",
    "aim",
    "aimed",
    "budget",
    "forecast",
    "predicted",
    "intended",
    "limit",
    "capacity",
];

/// True when what is left of a text states nothing: no number, no word of
/// rule or change, and none of the names the reader works with.
pub(super) fn harmless(residue: &str, names: &[String]) -> bool {
    residue
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '\'' | '%' | '$' | '@')))
        .all(|token| {
            let word = token.trim_matches('\'').trim_end_matches("'s");
            !(token
                .bytes()
                .any(|b| b.is_ascii_digit() || matches!(b, b'%' | b'$' | b'@'))
                || token.ends_with("n't")
                || DANGER.contains(&word)
                || UNSURE.contains(&word)
                || names
                    .iter()
                    .any(|name| name == word || same_noun(name, word)))
        })
}

// Words a question is asked with, whatever it is about.
const ASKING: &[&str] = &[
    "what",
    "which",
    "how",
    "much",
    "many",
    "is",
    "are",
    "was",
    "were",
    "be",
    "been",
    "did",
    "does",
    "do",
    "the",
    "a",
    "an",
    "of",
    "in",
    "at",
    "to",
    "for",
    "on",
    "by",
    "with",
    "from",
    "it",
    "its",
    "they",
    "them",
    "their",
    "there",
    "this",
    "that",
    "these",
    "those",
    "have",
    "has",
    "and",
    "now",
    "then",
    "find",
    "work",
    "out",
    "determine",
    "calculate",
    "compute",
    "give",
    "tell",
    "me",
    "us",
    "state",
    "value",
    "number",
    "amount",
    "quantity",
    "exactly",
    "up",
    "all",
    "so",
    "as",
    "say",
    "report",
    "identify",
    "name",
    "please",
    "figure",
];

/// True when a number is hedged or bounded: "about 8", "up to 30 kg".
/// Readers whose quantities are all exact refuse such a statement.
pub(super) fn hedged(text: &str) -> bool {
    re!(
        r"\b(?:more than|less than|fewer than|greater than|over|under|above|below|at least|at most|up to|close to|as much as|as many as|no more than|no less than|about|around|nearly|almost|roughly|approximately|some|maybe|perhaps|possibly|only|just|barely) \$?\d"
    )
    .is_match(text)
}

/// True for a word a question is asked with, whatever it is about.
pub(super) fn asking(word: &str) -> bool {
    ASKING.contains(&word)
}

/// Text from which understood parts are struck out, keeping every offset.
pub(super) struct Slate(pub(super) String);

impl Slate {
    pub(super) fn new(text: &str) -> Slate {
        Slate(text.to_string())
    }

    pub(super) fn strike(&mut self, range: std::ops::Range<usize>) {
        if self.0.is_char_boundary(range.start) && self.0.is_char_boundary(range.end) {
            let fill = "#".repeat(range.len());
            self.0.replace_range(range, &fill);
        }
    }

    /// Strike the first match and hand back its groups (0 is the whole).
    pub(super) fn take(&mut self, pattern: &regex::Regex) -> Option<Vec<String>> {
        let (range, groups) = {
            let c = pattern.captures(&self.0)?;
            let groups = c
                .iter()
                .map(|g| g.map_or(String::new(), |m| m.as_str().to_string()))
                .collect();
            (c.get(0)?.range(), groups)
        };
        self.strike(range);
        Some(groups)
    }

    /// Strike every match of a pattern that carries no information to keep.
    pub(super) fn drop_all(&mut self, pattern: &regex::Regex) {
        let found: Vec<_> = pattern.find_iter(&self.0).map(|m| m.range()).collect();
        for range in found {
            self.strike(range);
        }
    }

    pub(super) fn harmless(&self, names: &[String]) -> bool {
        harmless(&self.0, names)
    }
}

const TENS: &[&str] = &[
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

fn word_value(word: &str) -> Option<usize> {
    let tens = |w: &str| TENS.iter().position(|t| *t == w).map(|i| (i + 2) * 10);
    if let Some(i) = SMALL.iter().position(|w| *w == word) {
        return Some(i);
    }
    if let Some(n) = tens(word) {
        return Some(n);
    }
    let (high, low) = word.split_once('-')?;
    let unit = SMALL.iter().take(10).skip(1).position(|w| *w == low)? + 1;
    Some(tens(high)? + unit)
}

/// Rewrite number words as digits so later patterns meet one spelling.
/// "one" stays a word where it stands for a thing rather than a count.
pub(super) fn digits(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for m in re!(r"[a-z]+(?:-[a-z]+)*").find_iter(text) {
        let word = m.as_str();
        let glued = text
            .get(..m.start())
            .is_some_and(|t| t.ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '\''));
        // "one" is as often a word for a thing as a count; readers that
        // expect a count accept it as written.
        if let (false, false, Some(n)) = (glued, word == "one", word_value(word)) {
            out.push_str(text.get(copied..m.start()).unwrap_or(""));
            out.push_str(&n.to_string());
            copied = m.end();
        }
    }
    out.push_str(text.get(copied..).unwrap_or(""));
    let out =
        re!(r"\b(\d{1,2}) hundred and (\d{1,2})\b").replace_all(&out, |c: &regex::Captures| {
            let part = |i| {
                c.get(i)
                    .and_then(|m| m.as_str().parse::<u32>().ok())
                    .unwrap_or(0)
            };
            (part(1) * 100 + part(2)).to_string()
        });
    let out = re!(r"\b(\d{1,2}) hundred\b").replace_all(&out, "${1}00");
    // "1,230" is one number; "3, 4" is two.
    re!(r"\b(\d{1,3}),(\d{3})\b")
        .replace_all(&out, "$1$2")
        .into_owned()
}

/// Plain punctuation for the few typographic marks people paste in.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{2014}' => out.push_str("; "),
            '\u{2013}' | '\u{2212}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{a0}' => out.push(' '),
            '\u{d7}' => out.push('x'),
            _ => out.push(ch),
        }
    }
    out
}

const REPLY: &[&str] = &[
    "answer",
    "reply",
    "respond",
    "give",
    "return",
    "output",
    "write",
    "provide",
    "state",
    "report",
    "express",
    "enter",
    "supply",
    "submit",
    "show",
    "print",
    "with",
    "as",
    "in",
    "using",
    "by",
    "only",
    "just",
    "simply",
    "the",
    "a",
    "an",
    "your",
    "final",
    "result",
    "digits",
    "digit",
    "numerals",
    "numeral",
    "number",
    "numeric",
    "numerical",
    "integer",
    "whole",
    "single",
    "one",
    "bare",
    "plain",
    "value",
    "figure",
    "alone",
    "nothing",
    "but",
    "else",
    "other",
    "extra",
    "text",
    "and",
    "or",
    "no",
    "without",
    "leaving",
    "leave",
    "out",
    "off",
    "omitting",
    "omit",
    "not",
    "do",
    "don't",
    "include",
    "percent",
    "percentage",
    "sign",
    "signs",
    "symbol",
    "symbols",
    "unit",
    "units",
    "currency",
    "dollar",
    "words",
    "explanation",
    "working",
    "commentary",
    "punctuation",
    "labels",
    "label",
    "please",
    "it",
    "is",
    "should",
    "be",
    "must",
    "of",
    "for",
    "on",
    "its",
    "own",
    "itself",
    "that",
    "any",
    "anything",
    "to",
    "drop",
    "dropping",
    "excluding",
    "exclude",
    "form",
    "more",
    "further",
    "additional",
    "nothing",
];

// Things a reply may be told to leave out; asking for one is not understood.
const EXTRAS: &[&str] = &[
    "sign",
    "signs",
    "symbol",
    "symbols",
    "unit",
    "units",
    "words",
    "explanation",
    "working",
    "commentary",
    "punctuation",
    "labels",
    "label",
    "text",
];

/// The reply form, read from the closing instruction by its vocabulary.
/// `written` keeps the capitals the keys were given with; `units` are the
/// units the question itself asks in, which the reply may repeat.
fn reply(written: &str, units: &[String]) -> Option<Form> {
    let lower = written.to_ascii_lowercase();
    // "Answer in dollars": only a unit the question already uses.
    let lower = match re!(r"\bin ([a-z]+)\b").captures(&lower) {
        Some(c) if !REPLY.contains(&group_at(&c, 1)) => {
            units.contains(&unit(group_at(&c, 1))).then_some(())?;
            lower.replacen(c.get(0)?.as_str(), " ", 1)
        }
        _ => lower,
    };
    let keys: Vec<String> = re!(r#""([^"]+)""#)
        .captures_iter(written)
        .filter_map(|k| k.get(1).map(|m| m.as_str().to_string()))
        .collect();
    let bare = re!(r#""[^"]*""#).replace_all(&lower, " ");
    if bare.contains('"') {
        return None;
    }
    let words: Vec<&str> = bare
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '\'' | '-' | '%')))
        .filter(|w| !w.is_empty())
        .collect();
    let has = |w: &str| words.contains(&w);
    // Each thing named must be something to leave out, said plainly.
    const DROPS: &[&str] = &[
        "no",
        "without",
        "not",
        "don't",
        "omit",
        "omitting",
        "leaving",
        "leave",
        "drop",
        "dropping",
        "excluding",
        "exclude",
        "nothing",
    ];
    const GLUE: &[&str] = &[
        "a",
        "an",
        "the",
        "any",
        "or",
        "and",
        "dollar",
        "of",
        "out",
        "off",
        "percent",
        "percentage",
        "currency",
    ];
    const MORE: &[&str] = &[
        "else",
        "other",
        "extra",
        "anything",
        "text",
        "more",
        "further",
        "additional",
    ];
    let mut dropping = false;
    for (i, w) in words.iter().enumerate() {
        let next = words.get(i + 1).copied().unwrap_or("");
        if DROPS.contains(w) && !(*w == "nothing" && next == "but") {
            // "no digits" or "not as a number" would turn the form around:
            // what follows must be a thing to leave out.
            let after = words
                .iter()
                .skip(i + 1)
                .find(|w| !GLUE.contains(w))
                .copied();
            let left_out =
                after.is_some_and(|w| EXTRAS.contains(&w) || MORE.contains(&w) || w == "%");
            if !left_out {
                return None;
            }
            dropping = true;
        } else if EXTRAS.contains(w) || *w == "%" {
            if !dropping {
                return None;
            }
        } else if !GLUE.contains(w) && !MORE.contains(w) {
            dropping = false;
        }
    }
    if has("json") || !keys.is_empty() {
        const OBJECT: &[&str] = &[
            "json",
            "object",
            "keys",
            "key",
            "fields",
            "are",
            "each",
            "all",
            "every",
            "values",
            "integers",
            "whole-number",
            "numbers",
            "counts",
            "count",
            "having",
            "containing",
            "whose",
            "these",
            "following",
            "exactly",
            "mapped",
            "mapping",
            "this",
            "order",
            "valid",
            "compact",
            "raw",
            "have",
            "holding",
            "giving",
            "where",
            "named",
            "called",
            "labelled",
            "labeled",
            "them",
            "matching",
        ];
        let distinct = keys.iter().enumerate().all(|(i, k)| {
            !k.trim().is_empty() && keys.iter().skip(i + 1).all(|o| !o.eq_ignore_ascii_case(k))
        });
        let known = words.iter().all(|w| {
            REPLY.contains(w) || OBJECT.contains(w) || count(w) == i128::try_from(keys.len()).ok()
        });
        let shaped = has("json") && (has("object") || has("keys") || has("key"));
        return (shaped && keys.len() >= 2 && distinct && known).then_some(Form::Json(keys));
    }
    if !words.iter().all(|w| REPLY.contains(w) || *w == "%") {
        return None;
    }
    let whole = ["digits", "digit", "numerals", "numeral", "integer", "whole"];
    if whole.iter().any(|w| has(w)) {
        Some(Form::Whole)
    } else if ["number", "numeric", "numerical", "figure", "value"]
        .iter()
        .any(|w| has(w))
    {
        Some(Form::Number)
    } else {
        None
    }
}

/// An instruction that asks for a result without a question mark.
fn task(sentence: &str) -> bool {
    re!(
        r"^(?:please )?(?:work out|find|determine|calculate|compute|figure out|tell me|say|state|give|report|identify|name)\b"
    )
    .is_match(sentence)
}

impl Loose {
    /// Split a question into statements, the question and the reply form.
    /// `text` has single spaces and plain punctuation.
    pub(super) fn read(text: &str) -> Option<Loose> {
        if text
            .bytes()
            .any(|b| matches!(b, b'#' | b'@' | b'!') || b.is_ascii_control())
        {
            return None;
        }
        let lower = text.to_ascii_lowercase();
        let cut = sentences(&lower)?;
        if cut.len() < 3 || cut.len() > 14 {
            return None;
        }
        // The question is the one marked sentence, or failing that the
        // instruction just before the reply form.
        let marked: Vec<usize> = (0..cut.len())
            .filter(|&i| cut.get(i).is_some_and(|&(_, mark)| mark == b'?'))
            .collect();
        let at = match marked.as_slice() {
            [at] => *at,
            [] => {
                let at = cut.len().checked_sub(2)?;
                cut.get(at).filter(|(s, _)| task(s))?;
                at
            }
            _ => return None,
        };
        let (ask, _) = *cut.get(at)?;
        if at == 0 || at + 1 >= cut.len() {
            return None;
        }
        // The reply instruction keeps its capitals; find it by its length.
        let tail_start = cut.get(at + 1).map(|(s, _)| *s)?;
        let offset = lower.rfind(tail_start)?;
        let written = text.get(offset..)?.trim_end_matches('.');
        // Units the question is asked in, which the reply may name again.
        let mut units: Vec<String> = re!(r"\bhow many ([a-z]+)|\bin ([a-z]+)\b")
            .captures_iter(ask)
            .map(|c| unit(c.get(1).or(c.get(2)).map_or("", |m| m.as_str())))
            .collect();
        if lower.contains('$') {
            units.push("$".to_string());
        }
        let form = reply(written, &units)?;
        Some(Loose {
            facts: cut.iter().take(at).map(|(s, _)| digits(s)).collect(),
            ask: digits(ask),
            form,
        })
    }
}

impl Loose {
    /// True when the words left in the question are question words, words
    /// the reader allows, or words the statements used. A word met only in
    /// the question may ask for something that was never worked out.
    pub(super) fn settled(&self, residue: &str, allowed: &[&str]) -> bool {
        let told = |word: &str| {
            self.facts.iter().any(|fact| {
                fact.split(|ch: char| !ch.is_ascii_alphabetic())
                    .any(|w| w == word || same_noun(w, word))
            })
        };
        residue
            .split(|ch: char| !(ch.is_ascii_alphabetic() || ch == '\''))
            .map(|w| w.trim_matches('\'').trim_end_matches("'s"))
            .filter(|w| !w.is_empty())
            .all(|w| ASKING.contains(&w) || allowed.contains(&w) || told(w))
    }
}

impl Loose {
    /// True when a statement without a number sets the scene and no more:
    /// its words are question words, words the reader allows, or words
    /// that the numbered statements and the question already use. A
    /// sentence that brings new words and no number may bring a rule.
    pub(super) fn scene(&self, text: &str, allowed: &[&str]) -> bool {
        let numbered = |fact: &&String| fact.bytes().any(|b| b.is_ascii_digit());
        let told = |word: &str| {
            self.facts
                .iter()
                .filter(numbered)
                .chain([&self.ask])
                .any(|fact| {
                    fact.split(|ch: char| !ch.is_ascii_alphabetic())
                        .any(|w| w == word || same_noun(w, word))
                })
        };
        harmless(text, &[])
            && text
                .split(|ch: char| !(ch.is_ascii_alphabetic() || ch == '\''))
                .map(|w| w.trim_matches('\'').trim_end_matches("'s"))
                .filter(|w| !w.is_empty())
                .all(|w| ASKING.contains(&w) || allowed.contains(&w) || told(w))
    }
}

fn group_at<'a>(c: &regex::Captures<'a>, i: usize) -> &'a str {
    c.get(i).map_or("", |m| m.as_str())
}

/// Brackets set off an aside; read it as a clause of its own. Every
/// character keeps its place.
pub(super) fn unbracket(text: &str) -> String {
    text.replace(" (", ", ").replace(')', ",")
}

/// Cut a statement into clauses at the marks that separate them.
pub(super) fn clauses(sentence: &str) -> Vec<&str> {
    re!(r", and |; and |, but |; |: |, ")
        .split(sentence)
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect()
}
