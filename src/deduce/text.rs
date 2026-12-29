//! Reading helpers shared by the puzzle tools. A sentence is cut into
//! words, every word or phrase is replaced by a symbol from the tool's
//! vocabulary, and the tools match short patterns over those symbols. A
//! word that has no symbol stays visible as `?word`, so nothing a tool
//! does not understand can slip past it.

pub(super) use super::clause::{
    array_reply, compound, digit, digits_only, distinct, group, json_array, listed, name_only,
    scene, speaks, unknown,
};
use super::words::OPENERS;
pub(super) use super::words::{
    among, count, forms, harmless, lists, measure, member, ordinal, same_noun, singulars, Listing,
    DANGER,
};
use std::collections::{HashMap, HashSet};

/// Wordings on the left, separated by `|`; their symbol on the right. An
/// empty symbol means the wording carries nothing and is dropped.
pub(super) type Table = &'static [(&'static str, &'static str)];

pub(super) struct Lexicon {
    map: HashMap<&'static str, &'static str>,
    words: HashSet<&'static str>,
    longest: usize,
}

impl Lexicon {
    /// Earlier tables win where two tables hold the same wording.
    pub(super) fn new(tables: &[Table]) -> Lexicon {
        let mut lexicon = Lexicon {
            map: HashMap::new(),
            words: HashSet::new(),
            longest: 1,
        };
        for (phrases, symbol) in tables.iter().flat_map(|table| table.iter()) {
            for phrase in phrases.split('|') {
                lexicon.longest = lexicon.longest.max(phrase.split(' ').count());
                lexicon.words.extend(phrase.split(' '));
                lexicon.map.entry(phrase).or_insert(symbol);
            }
        }
        lexicon
    }

    pub(super) fn knows(&self, word: &str) -> bool {
        self.words.contains(word)
    }
}

/// Words every tool reads the same way.
pub(super) const BASE: Table = &[
    ("not|never", "not"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or", "or"),
    ("either", "either"),
    ("and|but|while|whereas|and also|though", "&"),
    ("exactly|precisely", "="),
    ("at least|no fewer than|no less than", ">="),
    ("at most|no more than", "<="),
    ("the|a|an", ""),
    ("who", "who"),
    ("which|what", "which"),
    ("how many", "howmany"),
];

/// For tools that read clause by clause: "but" always starts a new
/// clause, which "and" does not.
pub(super) const TURN: Table = &[
    ("but", "& but"),
    (
        "neither does|neither do|neither did|neither is|neither are|neither was|neither were",
        "nordo",
    ),
];

/// The wording of reply instructions.
pub(super) const REPLY: Table = &[
    (
        "reply|answer|respond|give|return|state|write|provide|output|report|present|express|format|list|listing|giving|containing|consisting",
        "",
    ),
    (
        "with|only|just|alone|as|your|me|please|simply|solely|it|should|be|must|is|are|full|complete|whole|entire|that lists|which lists|that has|that contains|made up",
        "",
    ),
    ("of|in|from|to|for|by|their|those|these", ""),
    (
        "no explanation|nothing else|no other text|without explanation|no extra text|no commentary|without commentary|no other words|and nothing else|and nothing more|nothing more|and give nothing else|and add nothing else|and say nothing else|and write nothing else|and no other text|and no explanation|with nothing else|with no explanation|with no other text",
        "",
    ),
    ("down to|through to|right down to|all the way to|all the way down to", ""),
    ("json array|array|json list", "arr"),
    ("json object|json map|json dictionary|json", "obj"),
    ("name|names", "names"),
    ("key|keys", "keys"),
    ("value|values", "vals"),
    ("order|ordered|sorted|arranged", "order"),
    ("alphabetical|alphabetically|alphabetic", "alpha"),
    ("digits|digit|number|integer|numeral|figure|whole number", "num"),
    ("single|one", "1"),
    ("word|words", "word"),
    ("that", "that"),
];

pub(super) struct Sentence<'a> {
    pub(super) text: &'a str,
    pub(super) ask: bool,
}

// A sentence ends at a full stop or question mark followed by a space or the
// end. Quoted speech stays inside its sentence, closing quote included.
pub(super) fn sentences(text: &str) -> Option<Vec<Sentence<'_>>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (at, byte) in bytes.iter().enumerate() {
        let last = bytes.get(at + 1).is_none_or(|next| *next == b' ');
        let stop = |b: Option<&u8>| matches!(b, Some(b'.' | b'?' | b'!'));
        let end = match byte {
            b'"' => {
                quoted = !quoted;
                (!quoted && last && at > 0 && stop(bytes.get(at - 1))).then_some(at + 1)
            }
            b'.' | b'?' | b'!' => (!quoted && last).then_some(at),
            _ => None,
        };
        if let Some(end) = end {
            let piece = text.get(start..end)?.trim();
            if piece.is_empty() {
                return None;
            }
            out.push(Sentence {
                text: piece,
                ask: *byte == b'?' || piece.ends_with("?\""),
            });
            start = at + 1;
        }
    }
    // Text after the last full stop, or an open quote, is not a sentence.
    (!quoted && text.get(start..)?.trim().is_empty()).then_some(out)
}

/// Cuts text into words. Commas, semicolons, colons, brackets and free
/// dashes become words of their own, as does a possessive ending;
/// "didn't" becomes "did not". Capitals are kept so names can be told.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for chunk in text.split(' ') {
        let mut core = chunk;
        let mut quoted = false;
        while let Some(rest) = core.strip_prefix(['(', '"', '\'']) {
            if core.starts_with('(') {
                out.push("(".into());
            }
            quoted |= core.starts_with('\'');
            core = rest;
        }
        let mut tail = Vec::new();
        loop {
            let plural_owner = core.ends_with("s'") && !quoted;
            let Some(rest) = core
                .strip_suffix(['.', '?', '!', ',', ';', ':', ')', '"', '\''])
                .filter(|_| !plural_owner)
            else {
                break;
            };
            let mark = core.get(rest.len()..).unwrap_or("");
            if [",", ";", ":", ")"].contains(&mark) {
                tail.push(mark.to_string());
            }
            core = rest;
        }
        if let Some(stem) = core.strip_suffix("n't") {
            let stem = match stem {
                "ca" => "can",
                "wo" => "will",
                _ => stem,
            };
            out.extend([stem.to_string(), "not".to_string()]);
        } else if let Some(owner) = core.strip_suffix("'s").or(core.strip_suffix('\'')) {
            out.extend([owner.to_string(), "'s".to_string()]);
        } else if !core.is_empty() {
            out.push(if core == "--" { "-" } else { core }.to_string());
        }
        out.extend(tail.into_iter().rev());
    }
    out
}

/// One sentence as words: those outside any quotation, and the quoted
/// words when somebody is speaking.
pub(super) struct Line {
    pub(super) words: Vec<String>,
    pub(super) quote: Option<Vec<String>>,
    pub(super) ask: bool,
}

fn line(sentence: &Sentence) -> Option<Line> {
    let mut parts = sentence.text.split('"');
    let (before, inside, after) = (parts.next()?, parts.next(), parts.next());
    if parts.next().is_some() || inside.is_some() != after.is_some() {
        return None;
    }
    let outside = format!("{before} {}", after.unwrap_or(""));
    Some(Line {
        words: words(outside.trim()),
        quote: inside.map(|said| words(said.trim())),
        ask: sentence.ask,
    })
}

fn name(word: &str) -> bool {
    let mut letters = word.bytes();
    (2..=12).contains(&word.len())
        && letters.next().is_some_and(|b| b.is_ascii_uppercase())
        && letters.all(|b| b.is_ascii_lowercase())
}

/// A prompt cut up for one tool: who it is about, the sentences that set
/// it up and give the clues, then the question and the reply instruction.
pub(super) struct Doc {
    pub(super) people: Vec<String>,
    pub(super) body: Vec<Line>,
    pub(super) question: Option<Vec<String>>,
    pub(super) reply: Vec<String>,
}

impl Doc {
    pub(super) fn new(sentences: &[Sentence], lexicon: &Lexicon) -> Option<Doc> {
        let mut lines: Vec<Line> = sentences.iter().map(line).collect::<Option<_>>()?;
        let people = people(&lines, lexicon);
        const ASKS: &str = "reply answer respond give return state write provide output list \
            report present express format your please name identify tell say show indicate \
            specify use print submit supply work determine find figure deduce decide establish";
        // The last sentence says how to reply. Before it may come more
        // instructions and one question.
        // "Starting with A, list them as a JSON array" is one too.
        let instructs = |line: &Line| {
            let first = line.words.first().map(|w| w.to_ascii_lowercase());
            first.is_some_and(|w| among(ASKS, &w))
                || line.words.iter().any(|w| w.eq_ignore_ascii_case("json"))
        };
        let mut start = lines.len().checked_sub(1)?;
        while start > 0
            && lines
                .get(start - 1)
                .is_some_and(|line| instructs(line) && !line.ask)
        {
            start -= 1;
        }
        if lines.get(start)?.ask {
            // A question that is also the last sentence carries no reply form.
            return None;
        }
        if start > 0 && lines.get(start - 1).is_some_and(|line| line.ask) {
            start -= 1;
        }
        let tail = lines.split_off(start);
        if tail.iter().any(|line| line.quote.is_some()) || lines.iter().any(|line| line.ask) {
            return None;
        }
        // "Work out who lives where." asks without a question mark: the
        // question starts at its asking word.
        let wh =
            |word: &String| among("who which what how where whose", &word.to_ascii_lowercase());
        let task = |line: &Line| line.words.iter().take(4).position(wh);
        let (question, replies) = match tail.split_first()? {
            (first, rest) if first.ask => (Some(first.words.clone()), rest),
            (first, rest) if !rest.is_empty() && task(first).is_some() => (
                first.words.get(task(first)?..).map(<[String]>::to_vec),
                rest,
            ),
            _ => (None, tail.as_slice()),
        };
        // Instructions that run over several sentences are read as one.
        let mut reply = Vec::new();
        for line in replies {
            if line.ask || line.quote.is_some() {
                return None;
            }
            if !reply.is_empty() {
                reply.push(",".to_string());
            }
            // "Name the six in order": the verb is not the word "name".
            let verb = line.words.first().is_some_and(|w| w == "Name");
            reply.extend(line.words.iter().skip(usize::from(verb)).cloned());
        }
        (!reply.is_empty() && people.len() <= 9).then_some(Doc {
            people,
            body: lines,
            question,
            reply,
        })
    }
}

// The names in a prompt, in order of first appearance: capitalised words
// seen inside a sentence, in a list or as a speaker. A capitalised word
// seen only at the start of sentences counts unless it is ordinary.
fn people(lines: &[Line], lexicon: &Lexicon) -> Vec<String> {
    let runs = || {
        lines
            .iter()
            .flat_map(|line| [Some(&line.words), line.quote.as_ref()])
            .flatten()
    };
    let lower: HashSet<&str> = runs()
        .flatten()
        .map(String::as_str)
        .filter(|w| w.bytes().all(|b| b.is_ascii_lowercase()))
        .collect();
    let ordinary = |word: &str| {
        let word = word.to_ascii_lowercase();
        let plural = format!("{word}s");
        let single = word.strip_suffix('s').unwrap_or(&word);
        [word.as_str(), plural.as_str(), single]
            .iter()
            .any(|form| lower.contains(form) || lexicon.knows(form))
            || among(OPENERS, word.as_str())
            || count(&word).is_some()
            || ordinal(&word).is_some()
    };
    // "A Knight" is a kind of person, not somebody's name; nor is a
    // capitalised word the tool reads as an ordinary one ("the Truthful").
    let titles: Vec<String> = runs()
        .flat_map(|run| run.windows(2))
        .filter(|pair| {
            matches!(
                pair.first().map(String::as_str),
                Some("a" | "an" | "A" | "An")
            )
        })
        .filter_map(|pair| pair.get(1).map(|word| word.to_ascii_lowercase()))
        .collect();
    let title = |word: &str| {
        let word = word.to_ascii_lowercase();
        lexicon.knows(&word) || titles.iter().any(|title| same_noun(title, &word))
    };
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        for run in [Some(&line.words), line.quote.as_ref()]
            .into_iter()
            .flatten()
        {
            for (at, word) in run.iter().enumerate() {
                let listed = matches!(run.get(at + 1).map(String::as_str), Some("," | "and"))
                    && run.get(at + 2).is_some_and(|next| name(next));
                // "Ada: ..." names a speaker when speech follows; "Scoring: ..." is a heading.
                let colon = run.get(at + 1).is_some_and(|next| next == ":");
                let speaks = colon && line.quote.is_some();
                let heading = colon && line.quote.is_none() && at == 0;
                let sure = listed || speaks || (!title(word) && (at > 0 || !ordinary(word)));
                if name(word) && sure && !heading && !out.contains(word) {
                    out.push(word.clone());
                }
            }
        }
    }
    out
}

/// Turns words into symbols for one tool.
pub(super) struct Reader<'a> {
    pub(super) people: &'a [String],
    pub(super) values: &'a [Vec<String>],
    /// Words with a symbol that holds for this prompt only.
    pub(super) extra: &'a [(String, String)],
    pub(super) lexicon: &'a Lexicon,
}

impl Reader<'_> {
    /// The symbols of a run of words, joined by single spaces.
    pub(super) fn read(&self, words: &[String]) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut at = 0;
        while let Some(word) = words.get(at) {
            let (used, symbol) = self.symbol(words, at, word);
            if !symbol.is_empty() {
                out.push(symbol);
            }
            at += used;
        }
        // A dropped aside leaves its two commas: "A, in turn, came".
        out.join(" ").replace(" , , ", " ")
    }

    fn symbol(&self, words: &[String], at: usize, word: &str) -> (usize, String) {
        if let Some(person) = self.people.iter().position(|p| p == word) {
            return (1, format!("@{person}"));
        }
        let lower = word.to_ascii_lowercase();
        if let Some((cat, value)) = self.value(&lower, true) {
            return (1, format!("#{cat}.{value}"));
        }
        if let Some((_, symbol)) = self.extra.iter().find(|(extra, _)| *extra == lower) {
            return (1, symbol.clone());
        }
        for len in (1..=self.lexicon.longest).rev() {
            let Some(run) = words.get(at..at + len) else {
                continue;
            };
            let phrase = run.join(" ").to_ascii_lowercase();
            if let Some(symbol) = self.lexicon.map.get(phrase.as_str()) {
                return (len, symbol.to_string());
            }
        }
        // Only a word with no reading of its own is taken for another
        // form of a value: "does" is not the plural of "doe".
        if let Some((cat, value)) = self.value(&lower, false) {
            return (1, format!("#{cat}.{value}"));
        }
        if let Some(n) = count(&lower) {
            return (1, n.to_string());
        }
        if let Some(n) = ordinal(&lower) {
            return (1, format!("o{n}"));
        }
        if [",", ";", ":", "(", ")", "-", "'s"].contains(&lower.as_str()) {
            return (1, lower);
        }
        // "higher-numbered" is read as its two halves.
        if lower.contains('-') {
            let parts: Vec<String> = lower.split('-').map(str::to_string).collect();
            let read = self.read(&parts);
            if !read.contains('?') {
                return (1, read);
            }
        }
        // Another form of a word that carries nothing carries nothing
        // either: "sell" where the tool knows "sells".
        for form in forms(&lower) {
            if let Some(symbol @ (&"" | &"v")) = self.lexicon.map.get(form.as_str()) {
                return (1, symbol.to_string());
            }
        }
        // Only a plain word can be left for a tool to judge; anything
        // else, such as a number too large to count with, fits nowhere.
        let wordy = lower.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
        (
            1,
            if wordy {
                format!("?{lower}")
            } else {
                "!".to_string()
            },
        )
    }

    // A value by its own word, or by another form of that word when no
    // other value could be meant.
    fn value(&self, word: &str, exact: bool) -> Option<(usize, usize)> {
        let all = || {
            self.values
                .iter()
                .enumerate()
                .flat_map(|(c, list)| list.iter().enumerate().map(move |(v, value)| (c, v, value)))
        };
        if exact {
            return all()
                .find(|(_, _, value)| *value == word)
                .map(|(c, v, _)| (c, v));
        }
        let near = |value: &str| value.len().max(word.len()) > 3 && same_noun(value, word);
        let mut close = all().filter(|(_, _, value)| near(value));
        let (c, v, _) = close.next()?;
        close.next().is_none().then_some((c, v))
    }
}
