//! Shared reading: sentences, tables and reply forms.

use super::exact::dec;

pub(super) struct Sentence {
    /// Text without the closing mark, single spaced.
    pub text: String,
    /// The list number when the sentence sits in a numbered rule.
    pub rule: Option<u32>,
    pub ask: bool,
}

pub(super) struct Doc<'a> {
    pub prose: Vec<Sentence>,
    pub data: Vec<Vec<&'a str>>,
}

impl<'a> Doc<'a> {
    pub(super) fn read(task: &'a str) -> Option<Doc<'a>> {
        let mut prose = Vec::new();
        let mut data = Vec::new();
        let mut block: Vec<&str> = Vec::new();
        for line in task.lines().map(str::trim).chain(std::iter::once("")) {
            if !line.is_empty() {
                block.push(line);
                continue;
            }
            // Prose lines end a sentence; rows and labelled lines do not.
            let wordy = |l: &str| l.ends_with(':') && l.split_whitespace().count() >= 4;
            let cut = block
                .iter()
                .position(|l| !(l.ends_with(['.', '?', '!']) || wordy(l)))
                .unwrap_or(block.len());
            let (words, rows) = block.split_at(cut);
            sentences(words, &mut prose);
            if !rows.is_empty() {
                data.push(rows.to_vec());
            }
            block.clear();
        }
        (!prose.is_empty() && prose.len() <= 40 && !data.is_empty() && data.len() <= 8)
            .then_some(Doc { prose, data })
    }
}

fn numbered(line: &str) -> Option<(u32, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 2 {
        return None;
    }
    let (number, rest) = line.split_at_checked(digits)?;
    let rest = rest
        .strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))?;
    Some((number.parse().ok()?, rest.trim()))
}

fn sentences(lines: &[&str], out: &mut Vec<Sentence>) {
    let mut text = String::new();
    let mut rule = None;
    for line in lines {
        if let Some((number, rest)) = numbered(line) {
            split(&text, rule, out);
            text = rest.to_string();
            rule = Some(number);
        } else {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(line);
        }
    }
    split(&text, rule, out);
}

fn split(text: &str, rule: Option<u32>, out: &mut Vec<Sentence>) {
    let bytes = text.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let last = bytes.get(i + 1).is_none_or(|n| n.is_ascii_whitespace());
        if !last || !matches!(b, b'.' | b'?' | b'!' | b';') {
            continue;
        }
        let piece = text.get(start..i).unwrap_or("");
        let lower = piece.to_ascii_lowercase();
        if b == b'.' && (lower.ends_with("e.g") || lower.ends_with("i.e")) {
            continue;
        }
        let words: Vec<&str> = piece.split_whitespace().collect();
        if !words.is_empty() {
            out.push(Sentence {
                text: words.join(" "),
                rule,
                ask: b == b'?',
            });
        }
        start = i + 1;
    }
    // A lead-in that ends with a colon is still a sentence to account for.
    let tail = text.get(start..).unwrap_or("").trim().trim_end_matches(':');
    let words: Vec<&str> = tail.split_whitespace().collect();
    if !words.is_empty() {
        out.push(Sentence {
            text: words.join(" "),
            rule,
            ask: false,
        });
    }
}

/// Singular and plural forms of one word compare equal, whatever the case.
pub(super) fn same_word(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    let plural = |one: &str, many: &str| {
        many.strip_suffix('s') == Some(one)
            || many.strip_suffix("es") == Some(one)
            || one
                .strip_suffix('y')
                .is_some_and(|stem| many.strip_suffix("ies") == Some(stem))
    };
    !a.is_empty() && !b.is_empty() && (a == b || plural(&a, &b) || plural(&b, &a))
}

pub(super) struct Table<'a> {
    /// Lower case, underscores read as spaces.
    pub head: Vec<String>,
    pub rows: Vec<Vec<&'a str>>,
}

impl<'a> Table<'a> {
    /// The one column whose header is this word.
    pub(super) fn col(&self, word: &str) -> Option<usize> {
        let word = word.replace('_', " ");
        let mut hits = (0..self.head.len())
            .filter(|&i| self.head.get(i).is_some_and(|h| same_word(h, word.trim())));
        let first = hits.next()?;
        hits.next().is_none().then_some(first)
    }

    pub(super) fn cells(&self, col: usize) -> impl Iterator<Item = &'a str> + '_ {
        self.rows
            .iter()
            .map(move |r| r.get(col).copied().unwrap_or(""))
    }

    /// True when every cell of the column is a yes or a no.
    pub(super) fn is_flag(&self, col: usize) -> bool {
        self.cells(col).all(|c| flag(c).is_some())
    }

    pub(super) fn is_number(&self, col: usize) -> bool {
        self.cells(col).all(|c| dec(c).is_some())
    }
}

/// A row's cell, empty when the row is short.
pub(super) fn cell<'a>(row: &[&'a str], col: usize) -> &'a str {
    row.get(col).copied().unwrap_or("")
}

pub(super) fn flag(cell: &str) -> Option<bool> {
    match cell.to_ascii_lowercase().as_str() {
        "yes" | "y" | "true" => Some(true),
        "no" | "n" | "false" => Some(false),
        _ => None,
    }
}

/// Reads a block of delimited rows under a header, with an optional title line.
pub(super) fn table<'a>(block: &[&'a str]) -> Option<Table<'a>> {
    let delimited = |l: &str| l.contains(['|', ',', '\t']);
    // A short undelimited first line is the table's title.
    let lines = match block {
        [first, rest @ ..] if rest.len() >= 2 && !delimited(first) => rest,
        _ => block,
    };
    let (first, rest) = lines.split_first()?;
    let sep = ['|', '\t', ','].into_iter().find(|&c| first.contains(c))?;
    // A table drawn with outer bars loses them; a ruled line under the header is skipped.
    let framed = sep == '|' && lines.iter().all(|l| l.starts_with('|'));
    let cells = |line: &'a str| -> Vec<&'a str> {
        let mut line = line;
        if framed {
            line = line.strip_prefix('|').unwrap_or(line);
            line = line.strip_suffix('|').unwrap_or(line);
        }
        line.split(sep).map(str::trim).collect()
    };
    let head: Vec<String> = cells(first)
        .iter()
        .map(|c| c.to_ascii_lowercase().replace('_', " "))
        .collect();
    let named = |h: &String| {
        h.starts_with(|c: char| c.is_ascii_lowercase())
            && h.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ')
    };
    let distinct = head
        .iter()
        .enumerate()
        .all(|(i, h)| !head.iter().skip(i + 1).any(|o| o == h));
    if !(2..=12).contains(&head.len()) || !head.iter().all(named) || !distinct {
        return None;
    }
    let ruled = |l: &str| l.bytes().all(|b| matches!(b, b'-' | b':' | b'|' | b' '));
    let rows: Vec<Vec<&str>> = rest
        .iter()
        .filter(|l| !ruled(l))
        .map(|l| cells(l))
        .collect();
    if rows.is_empty() || rows.len() > 200 || rows.iter().any(|r| r.len() != head.len()) {
        return None;
    }
    Some(Table { head, rows })
}

/// Words that state a rule or a condition. A scene-setting sentence has none.
const RULE_WORDS: &str =
    "if unless except excluding only not never no without instead suppose but however half \
    double twice triple discount discounted free cap capped minimum maximum least most than \
    ignore exclude skip round rounded per plus minus times before after above below over \
    under between first last top bottom when whenever also then or must should cannot always \
    extra bonus waived exempt treat assume";

/// Word beginnings that do the same in any of their forms.
const RULE_STEMS: &str =
    "doubl halv tripl exclud ignor skip waiv discount exempt penal surcharg bonus refund \
    deduct cancel count";

pub(super) fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '\'' || c == '-'))
        .filter(|w| !w.is_empty())
}

/// True for free text that sets no rule: no figures, no rule words and none of the
/// words the data itself uses.
pub(super) fn idle(text: &str, taken: &[&str]) -> bool {
    !text
        .bytes()
        .any(|b| b.is_ascii_digit() || matches!(b, b'$' | b'%' | b':' | b'='))
        && tokens(text).all(|w| {
            let lower = w.to_ascii_lowercase();
            !RULE_WORDS.split(' ').any(|rule| rule == lower)
                && !RULE_STEMS.split(' ').any(|stem| lower.starts_with(stem))
                && !taken.iter().any(|t| same_word(t, &lower))
        })
}

/// An opening sentence that only sets the scene.
pub(super) fn intro(sentence: &Sentence, taken: &[&str]) -> bool {
    !sentence.ask && sentence.rule.is_none() && idle(&sentence.text, taken)
}

/// The words a table uses for its flags and repeated labels; a scene-setter may not
/// lean on them, because those are what a rule would select on.
pub(super) fn taken<'a>(tables: &[&'a Table<'a>]) -> Vec<&'a str> {
    let mut out = Vec::new();
    for t in tables {
        for (c, name) in t.head.iter().enumerate() {
            let repeats = t
                .cells(c)
                .enumerate()
                .any(|(i, a)| t.cells(c).skip(i + 1).any(|b| a.eq_ignore_ascii_case(b)));
            if t.is_flag(c) {
                out.push(name.as_str());
            } else if repeats && !t.is_number(c) {
                out.extend(t.cells(c).flat_map(tokens).filter(|w| w.len() > 1));
            }
        }
    }
    out
}

/// Strips the request that opens a reply-form sentence, and a closing "and nothing else".
pub(super) fn reply(text: &str) -> Option<&str> {
    let found = re!(
        r"(?i-u)^(?:please )?(?:(?:reply|answer|respond|return|give|output|provide|report|state|write)(?: me)?(?: back)?(?: with| as)?(?: only| just)?(?: with| as)?|your (?:reply|answer|response|output) (?:should|must) be(?: only| just)?)\s+"
    )
    .find(text)?;
    let rest = text.get(found.end()..)?;
    let close = re!(r"(?i-u),? (?:and|with) nothing else$")
        .find(rest)
        .map_or(rest.len(), |m| m.start());
    rest.get(..close)
}

/// A money reply: the amount alone, two decimals, no currency sign. Any describing
/// words must come from the question itself, so they cannot ask for something new.
pub(super) fn money_form(rest: &str, context: &str) -> bool {
    let Some(c) = re!(
        r"(?i-u)^(?:only |just )?(?:the |a )?((?:[a-z]+ ){0,3}?)(?:amount|total|charge|sum|figure|number|bill|fees?|value)(?: only)?,?(?: with| to| as| in)?(?: exactly)? (?:two|2) decimals?(?: places?)?(?:,| and|, and)(?: with)? (?:no|without(?: a| any| the)?) (?:currency|dollar|pound|euro) ?(?:sign|symbol)s?$"
    )
    .captures(rest) else {
        return false;
    };
    const PLAIN: [&str; 7] = [
        "total", "overall", "combined", "grand", "final", "full", "whole",
    ];
    let known: Vec<&str> = tokens(context).collect();
    tokens(c.get(1).map_or("", |m| m.as_str())).all(|w| {
        PLAIN.contains(&w.to_ascii_lowercase().as_str()) || known.iter().any(|k| same_word(k, w))
    })
}

/// What the question is about: its opening sentence and anything it asks.
pub(super) fn context(doc: &Doc) -> String {
    let opening = doc.prose.first().map(|s| s.text.as_str());
    let asked = doc
        .prose
        .iter()
        .skip(1)
        .filter(|s| s.ask)
        .map(|s| s.text.as_str());
    opening
        .into_iter()
        .chain(asked)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Splits "a, b and c" into its items.
pub(super) fn list(text: &str) -> Vec<&str> {
    re!(r"(?i-u)\s*(?:,\s*(?:and\s+|or\s+)?|\s+and\s+|\s+or\s+)\s*")
        .split(text)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Stores a rule once; a second statement of the same rule defers.
pub(super) fn set<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(value);
    Some(())
}

/// Text of a capture group, empty when it took no part.
pub(super) fn group<'t>(c: &regex::Captures<'t>, i: usize) -> &'t str {
    c.get(i).map_or("", |m| m.as_str())
}
