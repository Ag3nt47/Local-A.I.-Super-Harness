//! A question read from its data. The layout is made uniform (bullets,
//! numbered lines, labelled lines and table rows become sentences), the
//! reply instruction is found wherever it stands, and what is left is a
//! list of sentences in which every number can be found with its unit.
//! A reader built on this strikes out what it has used and then checks
//! that nothing left over could change the answer.
use super::*;

pub(super) struct Sentence {
    /// Lower case, number words as digits, reply instruction removed.
    pub(super) text: String,
    /// True for the sentence that puts the question or sets the task.
    pub(super) asks: bool,
}

pub(super) struct Page {
    pub(super) sentences: Vec<Sentence>,
    pub(super) form: Form,
}

/// One number in a sentence.
#[derive(Clone, Debug)]
pub(super) struct Number {
    pub(super) at: usize,
    /// End of the digits (and of a `%` or ordinal ending).
    pub(super) end: usize,
    /// End of the word that follows, when one follows directly.
    pub(super) unit_end: usize,
    pub(super) value: Q,
    pub(super) money: bool,
    pub(super) percent: bool,
    pub(super) ordinal: bool,
    /// Written against a letter, as in `t20`.
    pub(super) glued: bool,
    /// The word that follows, in one spelling per unit; may be empty.
    pub(super) unit: String,
}

/// Every number of a sentence, in order.
pub(super) fn numbers(text: &str) -> Vec<Number> {
    let mut out = Vec::new();
    for c in re!(
        r"(\$ ?)?(\d+(?:\.\d+)?)(?:(st|nd|rd|th)\b|( ?%| percent\b| per cent\b)|[ -]?([a-z]+))?"
    )
    .captures_iter(text)
    {
        let (Some(all), Some(digits)) = (c.get(0), c.get(2)) else {
            continue;
        };
        let Some(value) = Q::parse(digits.as_str()) else {
            continue;
        };
        let before = text.get(..all.start()).unwrap_or("");
        let glued = before.ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '.');
        let tail = c.get(3).or(c.get(4)).map_or(digits.end(), |m| m.end());
        out.push(Number {
            at: all.start(),
            end: tail,
            unit_end: all.end(),
            value,
            money: c.get(1).is_some(),
            percent: c.get(4).is_some(),
            ordinal: c.get(3).is_some(),
            glued,
            unit: c.get(5).map_or(String::new(), |m| unit(m.as_str())),
        });
    }
    out
}

// Words that may state a rule, a change, a condition or a doubt. A reader
// strikes the ones its own structures explain; one left over means that
// something in the text was not understood.
const RISK: &[&str] = &[
    // negation, exception, condition, doubt
    "not",
    "no",
    "non",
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
    "average",
    "mean",
    "median",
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
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "twentieth",
    "hundredth",
    "fifths",
    "sixths",
    "sevenths",
    "eighths",
    "ninths",
    "tenths",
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
    "remain",
    "remains",
    "remained",
    "rest",
    "left",
    "leftover",
    "also",
    "only",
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
    "taxed",
    "fee",
    "fees",
    "bonus",
    "refund",
    "refunded",
    "refunds",
    "return",
    "returns",
    "returned",
    "returning",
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
    "gross",
    "round",
    "rounded",
    "rounding",
    "nearest",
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
    "delayed",
    "paused",
    "apply",
    "applies",
    "applied",
    "original",
    "initial",
    "previous",
    "final",
    // time and order
    "before",
    "after",
    "until",
    "later",
    "earlier",
    "next",
    "last",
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
    // other forms of reply
    "decimal",
    "decimals",
    "places",
    "string",
    "strings",
    "spelled",
    "spelt",
    "sorted",
    "array",
    "list",
    "unit",
    "units",
    "sign",
    "symbol",
    "words",
    "digits",
    "digit",
    "numerals",
    "json",
    "integer",
];

/// True for a word that may state a rule, a change, a condition or a doubt.
pub(super) fn risky(word: &str) -> bool {
    RISK.contains(&word) || free::unsure(word)
}

/// True when what is left of a text states nothing: no digit, no mark of
/// money or percentage and no risky word other than the ones allowed.
pub(super) fn clean(residue: &str, allowed: &[&str]) -> bool {
    // "how many" asks; it does not hedge.
    // Nor is the back of a van a thing given back, nor what things hold
    // "between them" a range, nor a list price a list.
    let residue = residue
        .replace("how many", "how")
        .replace("the back of", "of")
        .replace("between them", "")
        .replace("list price", "price")
        .replace("price list", "price");
    // "A returning customer" describes; nothing is returned.
    let residue = re!(r"\b(?:a|the|each|every|any) returning\b").replace_all(&residue, " ");
    // To hand over an amount is to pay it.
    let residue =
        re!(r"\b(hands?|handed|handing|forks?|forked|forking) over\b").replace_all(&residue, "$1");
    // "About" and "over" bound an amount; "about a matinee" and "over
    // the week" bound nothing.
    if re!(r"\b(?:about|around|over|under) (?:[a-z]+ )?[#\d$]").is_match(&residue) {
        return false;
    }
    // "Had the price been ..." supposes; "we had a sale" does not.
    if residue.trim_start().starts_with("had ") {
        return false;
    }
    residue
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '\'' | '%' | '$')))
        .all(|token| {
            let word = token.trim_matches('\'').trim_end_matches("'s");
            if allowed.contains(&word) {
                return true;
            }
            !(token
                .bytes()
                .any(|b| b.is_ascii_digit() || matches!(b, b'%' | b'$'))
                || token.ends_with("n't")
                || RISK.contains(&word))
        })
}

/// Turns of phrase put plainly, so that a risky word in one of them is not
/// taken for what it says elsewhere: work back to a cost, send the numbers
/// back, what I am after, goods that left the warehouse.
fn idioms(text: &str) -> String {
    let text = re!(r"\bwork back to\b").replace_all(text, "find");
    let text = re!(r"\bwork back\b").replace_all(&text, "work");
    let text = re!(
        r"\b(?:add(?:s|ed|ing)?|sum(?:s|med)?|tot(?:s|ted)) up to ((?:exactly |precisely )?[\d$])"
    )
    .replace_all(&text, "come to $1");
    let text = re!(r"\b(introduced|added|poured in|put in|goes in|went in|put back) instead\b")
        .replace_all(&text, "$1");
    let text = re!(r"\b(send|report)( me)? back\b").replace_all(&text, "$1$2");
    let text = re!(r"\b(?:am|is|are|i'm|we're) after is\b").replace_all(&text, "want is");
    let text = re!(r"\b(defined|described|given|shown|listed|stated|set out) (?:below|above)\b")
        .replace_all(&text, "$1");
    re!(r"\bleft the ([a-z]+)\b")
        .replace_all(&text, |c: &regex::Captures| {
            let place = c.get(1).map_or("", |m| m.as_str());
            match place {
                "next" | "following" | "day" | "end" | "rest" | "other" | "others"
                | "remaining" => {
                    format!("left the {place}")
                }
                _ => format!("departed the {place}"),
            }
        })
        .into_owned()
}

/// Words that order a story in time. Where a reader takes the order of
/// events from the numbers themselves, these say nothing more.
pub(super) const ORDER: &[&str] = &[
    "first",
    "second",
    "third",
    "then",
    "next",
    "later",
    "after",
    "finally",
    "final",
    "last",
    "initial",
    "initially",
    "original",
    "originally",
    "start",
    "end",
    "previous",
    "previously",
    "already",
    "since",
    "once",
    "again",
    "also",
    "further",
    "another",
    "more",
    "extra",
    "additional",
];

/// A sentence from which understood parts are struck, keeping offsets.
pub(super) fn strike(text: &mut String, range: std::ops::Range<usize>) {
    if range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end)
    {
        let fill = "#".repeat(range.len());
        text.replace_range(range, &fill);
    }
}

/// Strike every match of a pattern.
pub(super) fn strike_all(text: &mut String, pattern: &crate::harness::pattern::Regex) {
    let found: Vec<_> = pattern.find_iter(text).map(|m| m.range()).collect();
    for range in found {
        strike(text, range);
    }
}

/// The words of a text.
pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '\''))
        .map(|w| w.trim_matches('\'').trim_end_matches("'s"))
        .filter(|w| !w.is_empty())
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

/// Number words as digits. "one" stays a word: it is as often a pronoun
/// as a count, and a reader that expects a count reads it where it stands.
pub(super) fn digits(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for m in re!(r"[a-z]+(?:-[a-z]+)*").find_iter(text) {
        let word = m.as_str();
        let glued = text
            .get(..m.start())
            .is_some_and(|t| t.ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '\''));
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
            '\u{a0}' | '\t' => out.push(' '),
            '\u{d7}' => out.push('x'),
            '\u{2022}' => out.push('-'),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// One unit of text per line: a bullet, a numbered line, a labelled line
/// or a table row stands as a sentence of its own.
fn lines(text: &str) -> Vec<String> {
    let listed = text.trim().contains('\n');
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        // A rule under a table heading holds nothing.
        if line.is_empty()
            || line
                .bytes()
                .all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'=' | b'+'))
        {
            continue;
        }
        let line = re!(r"^(?:[-*+] +|\(?(?:\d{1,2}|[a-zA-Z])[.)] +)").replace(line, "");
        let mut line = if line.contains('|') {
            line.split('|')
                .map(str::trim)
                .filter(|cell| !cell.is_empty())
                .collect::<Vec<_>>()
                .join(": ")
        } else {
            line.into_owned()
        };
        if listed {
            if line.ends_with(':') {
                line.pop();
            }
            if !line.ends_with(['.', '?', '!']) {
                line = format!("{}.", line.trim_end_matches([';', ',']));
            }
        }
        out.push(line);
    }
    out
}

/// Cut a line into sentences. A full stop ends one only before a capital,
/// a digit or an opening mark, so "approx. 5" and "i.e. this" stay whole.
fn sentences(line: &str) -> Vec<(String, bool)> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &ch) in bytes.iter().enumerate() {
        if !matches!(ch, b'.' | b'?' | b'!') {
            continue;
        }
        let ends = match (bytes.get(i + 1), bytes.get(i + 2)) {
            (None, _) => true,
            (Some(b' '), None) => true,
            (Some(b' '), Some(&next)) => {
                ch != b'.'
                    || next.is_ascii_uppercase()
                    || next.is_ascii_digit()
                    || matches!(next, b'"' | b'$' | b'(' | b'{' | b'[')
            }
            (Some(b')' | b'"'), _) => bytes.get(i + 2).is_none_or(|&b| matches!(b, b' ' | b'.')),
            _ => false,
        };
        if ends {
            let sentence = unbracket(line.get(start..i).unwrap_or(""));
            if !sentence.is_empty() {
                out.push((sentence.to_string(), ch == b'?'));
            }
            start = i + 1;
        }
    }
    let rest = unbracket(line.get(start..).unwrap_or(""));
    if !rest.is_empty() {
        out.push((rest.to_string(), false));
    }
    out
}

/// A sentence that was an aside in brackets loses the bracket it kept.
fn unbracket(sentence: &str) -> &str {
    let sentence = sentence.trim().trim_start_matches(')').trim();
    match sentence.strip_prefix('(') {
        Some(inner) if !inner.contains(')') => inner.trim(),
        _ => sentence,
    }
}

// Words a reply instruction is made of.
const REPLY: &[&str] = &[
    "answer",
    "answers",
    "reply",
    "response",
    "respond",
    "replying",
    "answering",
    "responding",
    "give",
    "giving",
    "given",
    "return",
    "output",
    "write",
    "written",
    "provide",
    "state",
    "report",
    "express",
    "enter",
    "supply",
    "submit",
    "show",
    "print",
    "send",
    "present",
    "type",
    "with",
    "as",
    "in",
    "using",
    "use",
    "by",
    "only",
    "just",
    "simply",
    "solely",
    "purely",
    "the",
    "a",
    "an",
    "your",
    "my",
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
    "including",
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
    "this",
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
    "i",
    "need",
    "want",
    "me",
    "are",
    "required",
    "consist",
    "consisting",
    "made",
    "up",
    "thanks",
    "thank",
    "you",
    "will",
    "there",
    "here",
    "at",
    "all",
    "kind",
    "sort",
    "steps",
    "reasoning",
    "workings",
    "needed",
    "necessary",
    "suffices",
    "suffice",
    "enough",
    "fine",
    "do",
    "back",
    "besides",
    "everything",
    "beyond",
    "prose",
    "preamble",
    "comment",
    "comments",
    "note",
    "notes",
    "markdown",
    "code",
    "block",
    "blocks",
    "fences",
    "formatting",
    "sentence",
    "sentences",
    "letters",
    "looking",
    "pls",
    "plz",
    "cheers",
];

// Further words of an instruction that asks for an object with named keys.
const OBJECT: &[&str] = &[
    "json",
    "object",
    "keys",
    "key",
    "fields",
    "each",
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
    "order",
    "valid",
    "compact",
    "raw",
    "have",
    "holding",
    "where",
    "named",
    "called",
    "labelled",
    "labeled",
    "them",
    "matching",
    "keyed",
    "like",
    "such",
    "example",
    "pattern",
    "shape",
    "format",
    "formatted",
    "real",
    "actual",
    "correct",
    "filled",
    "under",
    "integer-valued",
    "respective",
    "corresponding",
    "quantity",
    "quantities",
    "field",
    "property",
    "properties",
    "entries",
    "entry",
    "line",
    "positive",
    "whole-numbers",
    "against",
    "being",
    "add",
    "those",
    "right",
    "inside",
    "exact",
    "tally",
    "tallies",
    "sold",
    "three",
    "two",
    "four",
    "five",
    "3",
    "2",
    "4",
    "5",
    "one-line",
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
    "workings",
    "commentary",
    "punctuation",
    "labels",
    "label",
    "text",
    "steps",
    "reasoning",
    "prose",
    "preamble",
    "comment",
    "comments",
    "note",
    "notes",
    "markdown",
    "code",
    "block",
    "blocks",
    "fences",
    "formatting",
    "sentence",
    "sentences",
    "letters",
];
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
    "include",
    "show",
    "your",
    "at",
    "all",
    "kind",
    "sort",
];
const MORE: &[&str] = &[
    "else",
    "other",
    "extra",
    "anything",
    "more",
    "further",
    "additional",
    "everything",
    "besides",
    "beyond",
];

/// One piece of a sentence as the reply reader sees it.
enum Piece {
    Word(String),
    /// A quoted key, or the keys of an object shown as an example.
    Keys(Vec<String>),
}

fn pieces(sentence: &str) -> Option<Vec<(Piece, usize, usize)>> {
    let mut out = Vec::new();
    for m in re!(r#"\{[^{}]*\}|"[^"]*"|[A-Za-z0-9][A-Za-z0-9'-]*|%"#).find_iter(sentence) {
        let text = m.as_str();
        let piece = if text.starts_with('{') || text.starts_with('"') {
            let keys: Vec<String> = re!(r#""([^"]+)""#)
                .captures_iter(text)
                .filter_map(|k| k.get(1).map(|m| m.as_str().to_string()))
                .collect();
            if keys.is_empty() {
                return None;
            }
            Piece::Keys(keys)
        } else {
            Piece::Word(text.to_ascii_lowercase())
        };
        out.push((piece, m.start(), m.end()));
    }
    Some(out)
}

/// The form a run of reply words asks for; `None` when it names no form
/// or says something this module does not do.
fn form_of(run: &[&(Piece, usize, usize)]) -> Option<Option<Form>> {
    let words: Vec<&str> = run
        .iter()
        .filter_map(|(p, _, _)| match p {
            Piece::Word(w) => Some(w.as_str()),
            Piece::Keys(_) => None,
        })
        .collect();
    let has = |w: &str| words.contains(&w);
    let keys_shown = run
        .iter()
        .map(|(p, _, _)| match p {
            Piece::Keys(k) => k.len(),
            Piece::Word(_) => 0,
        })
        .sum::<usize>();
    let keys_shown = i128::try_from(keys_shown).ok()?;
    // A thing named must be something to leave out, said plainly:
    // "no digits" or "not as a number" would turn the form around.
    let mut dropping = false;
    for (i, w) in words.iter().enumerate() {
        let next = words.get(i + 1).copied().unwrap_or("");
        // "With these three words as the keys" names the keys.
        let names_keys = has("json")
            && *w == "words"
            && !dropping
            && i > 0
            && words
                .get(i - 1)
                .is_some_and(|b| count(b) == Some(keys_shown) || matches!(*b, "these" | "those"));
        if names_keys {
            continue;
        }
        // "Add nothing" is part of the form; "add this" changes the answer.
        let told_not = i > 0
            && words
                .get(i - 1)
                .is_some_and(|b| matches!(*b, "not" | "don't" | "without"));
        if *w == "add" && next != "nothing" && !told_not {
            return None;
        }
        if *w == "nothing" && i > 0 && words.get(i - 1) == Some(&"add") {
            dropping = true;
            continue;
        }
        if DROPS.contains(w) && !(*w == "nothing" && next == "but") {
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
    let keys: Vec<String> = run
        .iter()
        .filter_map(|(p, _, _)| match p {
            Piece::Keys(k) => Some(k.clone()),
            Piece::Word(_) => None,
        })
        .flatten()
        .collect();
    if !keys.is_empty() || has("json") {
        let distinct = keys.iter().enumerate().all(|(i, k)| {
            !k.trim().is_empty() && keys.iter().skip(i + 1).all(|o| !o.eq_ignore_ascii_case(k))
        });
        let shaped = has("json") && (has("object") || has("keys") || has("key"))
            || run
                .iter()
                .any(|(p, _, _)| matches!(p, Piece::Keys(k) if k.len() > 1));
        // A count of keys, when given, must be the count shown.
        let counted = words.iter().all(|w| match count(w) {
            Some(n) if *w != "one" => i128::try_from(keys.len()).ok() == Some(n),
            _ => true,
        });
        return (shaped && keys.len() >= 2 && distinct && counted)
            .then_some(Some(Form::Json(keys)));
    }
    let whole = ["digits", "digit", "numerals", "numeral", "integer"];
    if whole.iter().any(|w| has(w)) || has("whole") && has("number") {
        Some(Some(Form::Whole))
    } else if ["number", "numeric", "numerical", "figure"]
        .iter()
        .any(|w| has(w))
    {
        Some(Some(Form::Number))
    } else {
        Some(None)
    }
}

/// Take the reply instruction out of a sentence. It is the longest run of
/// reply words at the end of the sentence, or failing that at its start,
/// that names a form. Returns the form and what is left of the sentence.
fn reply(sentence: &str) -> Option<(Option<Form>, String, bool)> {
    let all = pieces(sentence)?;
    let object = sentence.to_ascii_lowercase().contains("json") || sentence.contains('{');
    let fits = |p: &Piece| match p {
        Piece::Keys(_) => true,
        Piece::Word(w) => {
            REPLY.contains(&w.as_str()) || w == "%" || object && OBJECT.contains(&w.as_str())
        }
    };
    let formed = |p: &Piece| match p {
        Piece::Keys(_) => true,
        Piece::Word(w) => matches!(
            w.as_str(),
            "digits"
                | "digit"
                | "numerals"
                | "numeral"
                | "integer"
                | "number"
                | "numeric"
                | "numerical"
                | "figure"
                | "json"
        ),
    };
    let tail = all.iter().rev().take_while(|(p, _, _)| fits(p)).count();
    // An opening run ends with what describes the object; common words
    // after that ("giving the number of ...") belong to the task.
    let head = all.iter().take_while(|(p, _, _)| fits(p)).count();
    let head = all
        .iter()
        .take(head)
        .rposition(|(p, _, _)| match p {
            Piece::Keys(_) => true,
            Piece::Word(w) => OBJECT.contains(&w.as_str()),
        })
        .map_or(0, |i| i + 1);
    let mut from = all.len() - tail;
    // A run that is only part of the sentence begins at a word that leads
    // into an instruction or after a break; "the 5th number I write" does not.
    const LEADS: &[&str] = &[
        "reply",
        "answer",
        "respond",
        "replying",
        "answering",
        "responding",
        "give",
        "giving",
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
        "send",
        "present",
        "type",
        "as",
        "in",
        "using",
        "with",
        "use",
        "please",
        "your",
        "just",
        "only",
    ];
    while from > 0 && from < all.len() {
        let led = all.get(from).is_some_and(|(p, at, _)| {
            let gap = all
                .get(from - 1)
                .and_then(|(_, _, end)| sentence.get(*end..*at))
                .unwrap_or("");
            matches!(p, Piece::Word(w) if LEADS.contains(&w.as_str()))
                || gap.contains([',', ';', ':', '('])
        });
        if led {
            break;
        }
        from += 1;
    }
    let mut left = sentence.to_string();
    let mut found = None;
    let mut led = false;
    if all.iter().skip(from).any(|(p, _, _)| formed(p)) {
        let run: Vec<_> = all.iter().skip(from).collect();
        found = Some(form_of(&run)?);
        // What follows a break in the instruction must itself be about the
        // reply; "..., and a dollar is given back" is not.
        let told = run
            .first()
            .and_then(|(_, at, _)| sentence.get(*at..))
            .unwrap_or("")
            .to_ascii_lowercase();
        let about = re!(
            r#""|\b(?:digits?|numerals?|integers?|numbers?|numeric(?:al)?|figure|json|objects?|keys?|fields?|values?|whole-numbers?|whole-number|counts?|quantit\w+|one-line|no|not|without|nothing|don't|omit\w*|only|just|alone|please|pls|plz|thanks|thank|cheers|answer|reply|format|form|order|symbols?|units?|signs?|suffices?|enough|fine)\b"#
        );
        let parts = re!(r"\{[^{}]*\}").replace_all(&told, "\"\"").into_owned();
        if re!(r"[;:(),]")
            .split(&parts)
            .any(|part| words(part).next().is_some() && !about.is_match(part))
        {
            return None;
        }
        let cut = run.first().map_or(sentence.len(), |(_, at, _)| *at);
        left = sentence.get(..cut)?.to_string();
    } else if object && head < all.len() && all.iter().take(head).any(|(p, _, _)| formed(p)) {
        // A sentence that opens with the instruction and goes on to the task.
        led = true;
        let run: Vec<_> = all.iter().take(head).collect();
        found = Some(form_of(&run)?);
        let cut = run.last().map_or(0, |(_, _, end)| *end);
        left = sentence.get(cut..)?.to_string();
        // "..., and no other text" may still close it.
        let rest = pieces(&left)?;
        let tail = rest.iter().rev().take_while(|(p, _, _)| fits(p)).count();
        let run: Vec<_> = rest.iter().skip(rest.len() - tail).collect();
        let drops = run
            .iter()
            .any(|(p, _, _)| matches!(p, Piece::Word(w) if DROPS.contains(&w.as_str())));
        if drops && tail < rest.len() {
            form_of(&run)?;
            let cut = run.first().map_or(left.len(), |(_, at, _)| *at);
            left = left.get(..cut)?.to_string();
        }
    } else if tail == all.len() && !all.is_empty() {
        // "Nothing else." or "Show no working." adds no form.
        let run: Vec<_> = all.iter().collect();
        let drops = run
            .iter()
            .any(|(p, _, _)| matches!(p, Piece::Word(w) if DROPS.contains(&w.as_str())));
        if drops {
            form_of(&run)?;
            return Some((None, String::new(), false));
        }
    }
    let Some(form) = found else {
        return Some((None, sentence.to_string(), false));
    };
    // What is left ends where the instruction began: drop the joining words.
    let left = left.trim().trim_matches([',', ';', ':']).trim();
    let left = re!(r"(?i)(?:,|;)? ?\b(?:and|then|but|please)$").replace(left, "");
    let left = left.trim().trim_matches([',', ';', ':', '(']).trim();
    Some((form, left.to_string(), led))
}

/// How surely a sentence puts the question. Only the surest kind found in
/// a text is believed: "I need a figure for an invoice" sets the scene when
/// a real question follows, and so does "Can you price up a job for me?".
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Asking {
    No,
    Request,
    Wish,
    Task,
}

fn asking(sentence: &str, marked: bool) -> Asking {
    // "What I know: ..." tells; it does not ask.
    let told = re!(
        r"^(?:here is |here's |this is )?what (?:i|we) (?:do )?(?:know|have|remember)\b(?:,|:| is\b)"
    );
    if told.is_match(sentence) && !re!(r"\bhow (?:many|much)\b").is_match(sentence) {
        return if marked { Asking::Request } else { Asking::No };
    }
    let task = re!(
        r"^(?:(?:please|now|then|so|and|also|finally|question|task|required)[,:]? )*(?:find|work (?:out|back)|determine|calculate|compute|figure out|tell me|let me (?:have|know)|say|state|give|report|identify|name|evaluate|deduce|establish|show|send|what i|what we|reply with|answer with|respond with)\b|\bhow many\b|\bhow much\b|, (?:and |then |and then |and so )?(?:find|calculate|determine|work out|compute|state)\b|\bwhat (?:is|was|are|were|did|does|do|will)\b|^(?:what|which|required|question|wanted)\b"
    );
    let wish =
        re!(r"^(?:[a-z ]{0,40}[ ,])?(?:i need|i want|i'd like|i would like|we need|we want)\b");
    if wish.is_match(sentence) && !re!(r"\bhow (?:many|much)\b|\bwhat\b").is_match(sentence) {
        Asking::Wish
    } else if task.is_match(sentence) {
        Asking::Task
    } else if marked {
        let polite = re!(r"\b(?:please|help)\b").is_match(sentence)
            && !re!(r"\b(?:what|which|how|number|total|count|split)\b").is_match(sentence);
        if polite {
            Asking::Request
        } else {
            Asking::Task
        }
    } else {
        Asking::No
    }
}

/// "How many X, given that A and B?" and "If A and B, how many X?" as the
/// question and the statements it rests on.
fn unfold(sentence: &str) -> Option<(String, String)> {
    // A supposed change to the facts is not one of them.
    let supposed = re!(
        r"\b(?:had (?:been|there)|were to|was to|even|odd|otherwise|only|would|what if|instead|then have)\b"
    );
    if supposed.is_match(sentence) {
        return None;
    }
    let asks = |part: &str| re!(r"\bhow (?:many|much)\b|\bwhat\b|\bwhich\b").is_match(part);
    let split = |cut: &regex::Match, facts_last: bool| {
        let (a, b) = (sentence.get(..cut.start())?, sentence.get(cut.end()..)?);
        let (ask, facts) = if facts_last { (a, b) } else { (b, a) };
        (asks(ask) && !asks(facts) && numbers(facts).len() > 2)
            .then(|| (ask.trim().to_string(), facts.trim().to_string()))
    };
    if let Some(cut) = re!(r",? (?:given that|knowing that|if|when) ").find(sentence) {
        return split(&cut, true);
    }
    let opening = re!(r"^(?:given that|knowing that|if|when) ").find(sentence)?;
    let rest = sentence.get(opening.end()..)?;
    let cut = re!(r"(?:,|;)(?: then)? (?:how|what|which)\b").find(rest)?;
    let ask = rest.get(cut.start()..)?.trim_start_matches([',', ';', ' ']);
    let facts = rest.get(..cut.start())?;
    (!asks(facts) && numbers(facts).len() > 2).then(|| (ask.to_string(), facts.to_string()))
}

/// "Bay 2", "shed no. 4": a number that is only a name. It is dropped when
/// the text knows a single one of the kind, so nothing is confused by it.
fn unlabel(text: &str) -> String {
    let label = re!(
        r"(?i)\b(bay|tank|vessel|vat|barn|shed|room|platform|depot|shop|store|site|hall|floor|gate|lane|line|pump|machine|building|warehouse|stall|route|batch|case|sheet|page|lot|unit)(?: no\.?| number)? (\d{1,3})\b(?: (?:[a-z]+)|[.,:%])?"
    );
    let measure = |tail: &str| {
        let word = tail.rsplit(' ').next().unwrap_or("");
        tail.ends_with('%')
            || matches!(
                unit(word).as_str(),
                "kg" | "g"
                    | "lb"
                    | "oz"
                    | "l"
                    | "ml"
                    | "gal"
                    | "km"
                    | "mile"
                    | "m"
                    | "$"
                    | "tonne"
                    | "ton"
                    | "percent"
            )
    };
    let found: Vec<(std::ops::Range<usize>, String, String)> = label
        .captures_iter(text)
        .filter(|c| !c.get(0).is_some_and(|m| measure(m.as_str())))
        .filter_map(|c| {
            Some((
                c.get(2)?.range(),
                c.get(1)?.as_str().to_ascii_lowercase(),
                c.get(2)?.as_str().to_string(),
            ))
        })
        .collect();
    let mut out = text.to_string();
    for (range, noun, name) in found.iter().rev() {
        if found.iter().all(|(_, n, other)| n != noun || other == name) {
            out.replace_range(range.clone(), "");
        }
    }
    out
}

impl Page {
    pub(super) fn read(task: &str) -> Option<Page> {
        if task.len() > 1600 {
            return None;
        }
        let text = plain(task);
        if !text.is_ascii()
            || text.bytes().any(|b| {
                matches!(b, b'#' | b'@' | b'~' | b'^' | b'\\') || b.is_ascii_control() && b != b'\n'
            })
        {
            return None;
        }
        // A heading such as "Question 4 [5 marks]." says nothing.
        let text = re!(
            r"(?i)^\s*(?:question|problem|exercise|puzzle|task|q|no\.?)\s*\.?\s*\d{1,3}[a-z]?\s*[.:)]?\s*(?:[\[(]\s*\d{1,2}\s*(?:marks?|points?|pts)\s*[\])])?\s*[.:]?\s*"
        )
        .replace(&text, "");
        let text = re!(r"(?i)\bi\.e\.,?").replace_all(&text, "that is,");
        let text = re!(r"(?i)\be\.g\.,?").replace_all(&text, "for example,");
        let text =
            re!(r"(?i)\b(?:can|could|would|will) (?:you|someone|somebody|anyone) (?:please )?")
                .replace_all(&text, "Please ");
        // "More in number": a manner of comparing, not a form of reply.
        let text = re!(r"(?i)\bin number\b").replace_all(&text, "numerically");
        // A dash that sets off an aside is a comma; before a percentage or
        // in a formula it takes away.
        let text = re!(r"([a-zA-Z)]{2}) - ([a-zA-Z]|\d+(?:\.\d+)? ?[a-zA-Z])")
            .replace_all(&text, "$1, $2");
        let text = re!(r"([a-zA-Z)]{2}) - ([a-zA-Z])").replace_all(&text, "$1, $2");
        // What somebody says in the story is part of it.
        let text = re!(r#""([^"{}]*)""#).replace_all(&text, |c: &regex::Captures| {
            let inner = c.get(1).map_or("", |m| m.as_str());
            if inner.ends_with([',', '.', '?']) || inner.split(' ').count() > 4 {
                inner.to_string()
            } else {
                format!("\"{inner}\"")
            }
        });
        let text = unlabel(&text);
        let mut sentences_out: Vec<Sentence> = Vec::new();
        let mut forms = Vec::new();
        let mut surest = Vec::new();
        for line in lines(&text) {
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            for (sentence, marked) in sentences(&line) {
                // The label of a step says nothing.
                let sentence = re!(
                    r"(?i)\b(?:step|operation|stage|phase) (?:\d{1,2}|one|two|three|four|five|six)\b[:,.]?|\b(?:swap|exchange|change|move|transfer|refill|round) (?:\d{1,2}|one|two|three|four|five|six) ?:"
                )
                .replace_all(&sentence, " ");
                let sentence = re!(
                    r"(?i)^ ?(?:the )?(?:first|second|third|fourth|next|last|final) (?:step|change|swap|operation|exchange|replacement|stage|round|refill|dilution|transfer|top-up|move|action) ?:"
                )
                .replace_all(&sentence, " ");
                let (form, left, led) = reply(sentence.trim())?;
                forms.extend(form);
                let left = left.trim();
                if left.is_empty() {
                    continue;
                }
                // A key or an object outside the instruction is not understood.
                if left.contains(['"', '{', '}']) {
                    return None;
                }
                let lower = idioms(&digits(&left.to_ascii_lowercase()));
                let mut told = Vec::new();
                let ask = match unfold(&lower) {
                    Some((ask, facts)) => {
                        told.push(facts);
                        ask
                    }
                    None => lower,
                };
                let sure = if led {
                    Asking::Task
                } else {
                    asking(&ask, marked)
                };
                surest.push(sure);
                sentences_out.push(Sentence {
                    text: ask,
                    asks: false,
                });
                for facts in told {
                    surest.push(Asking::No);
                    sentences_out.push(Sentence {
                        text: facts,
                        asks: false,
                    });
                }
            }
        }
        let top = surest
            .iter()
            .copied()
            .fold(Asking::No, |a, b| if b > a { b } else { a });
        for (sentence, sure) in sentences_out.iter_mut().zip(&surest) {
            sentence.asks = top != Asking::No && *sure == top;
        }
        if sentences_out.is_empty() || sentences_out.len() > 24 {
            return None;
        }
        // One form: an object if one is asked for, digits before a number.
        let form = if let Some(i) = forms.iter().position(|f| matches!(f, Form::Json(_))) {
            if forms.iter().filter(|f| matches!(f, Form::Json(_))).count() > 1 {
                return None;
            }
            forms.swap_remove(i)
        } else if forms.contains(&Form::Whole) {
            Form::Whole
        } else if forms.contains(&Form::Number) {
            Form::Number
        } else {
            return None;
        };
        Some(Page {
            sentences: sentences_out,
            form,
        })
    }

    /// The sentences as text that a reader may strike parts from.
    pub(super) fn slates(&self) -> Vec<String> {
        self.sentences.iter().map(|s| s.text.clone()).collect()
    }
}

/// Clauses of a sentence with their offsets: cut at the marks and joining
/// words that separate one statement from the next.
pub(super) fn clauses(sentence: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    for m in re!(r", and |; and |, but |, while |, whereas |; |: |, | \(|\) ?| and (?:then |finally |after that )?(?:the|a|an|it|he|she|they|its|his|her|their|there|each|every|if|when|then|finally|\d+ ?%|tax)\b").find_iter(sentence) {
        let keep = if m.as_str().starts_with(" and") { 5 } else { m.len() };
        if let Some(part) = sentence.get(start..m.start()) {
            out.push((start, part));
        }
        start = (m.start() + keep).min(m.end());
    }
    if let Some(part) = sentence.get(start..) {
        out.push((start, part));
    }
    out.retain(|(_, c)| !c.trim().is_empty());
    out
}

/// The place an ordinal names, in words or digits.
pub(super) fn ordinal(s: &str) -> Option<usize> {
    const WORDS: [&str; 20] = [
        "first",
        "second",
        "third",
        "fourth",
        "fifth",
        "sixth",
        "seventh",
        "eighth",
        "ninth",
        "tenth",
        "eleventh",
        "twelfth",
        "thirteenth",
        "fourteenth",
        "fifteenth",
        "sixteenth",
        "seventeenth",
        "eighteenth",
        "nineteenth",
        "twentieth",
    ];
    const TENS: [(&str, &str, usize); 8] = [
        ("twenty", "twentieth", 20),
        ("thirty", "thirtieth", 30),
        ("forty", "fortieth", 40),
        ("fifty", "fiftieth", 50),
        ("sixty", "sixtieth", 60),
        ("seventy", "seventieth", 70),
        ("eighty", "eightieth", 80),
        ("ninety", "ninetieth", 90),
    ];
    if let Some(i) = WORDS.iter().position(|w| *w == s) {
        return Some(i + 1);
    }
    if s == "hundredth" {
        return Some(100);
    }
    for (stem, whole, n) in TENS {
        if s == whole {
            return Some(n);
        }
        if let Some(unit) = s.strip_prefix(stem).and_then(|r| r.strip_prefix('-')) {
            return WORDS
                .iter()
                .take(9)
                .position(|w| *w == unit)
                .map(|i| n + i + 1);
        }
    }
    let digits = s.trim_end_matches(|ch: char| ch.is_ascii_lowercase());
    let n: usize = (digits.len() <= 6).then(|| digits.parse().ok())??;
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    (s.strip_prefix(digits) == Some(suffix)).then_some(n)
}
