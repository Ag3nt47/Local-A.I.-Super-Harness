//! Shared reading: sentences and tables.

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
    // "rated 4.5 or above" speaks of the column "rating".
    let verb = |noun: &str, done: &str| {
        noun.strip_suffix("ing")
            .is_some_and(|stem| stem.len() >= 3 && done.strip_suffix("ed") == Some(stem))
    };
    !a.is_empty()
        && !b.is_empty()
        && (a == b || plural(&a, &b) || plural(&b, &a) || verb(&a, &b) || verb(&b, &a))
}

pub(super) struct Table<'a> {
    /// The line above the header, in lower case; empty when there is none.
    pub title: String,
    /// Lower case, underscores read as spaces.
    pub head: Vec<String>,
    pub rows: Vec<Vec<&'a str>>,
}

impl<'a> Table<'a> {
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
    let (title, lines) = match block {
        [first, rest @ ..] if rest.len() >= 2 && !delimited(first) => (*first, rest),
        _ => ("", block),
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
    let title = title.trim_end_matches(':').to_ascii_lowercase();
    Some(Table { title, head, rows })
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
