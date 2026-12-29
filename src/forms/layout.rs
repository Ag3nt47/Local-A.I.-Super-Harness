//! Cutting a question into its rules and its block of records, wherever
//! the records stand and however the rules are set out.

/// Rows beyond this are more than an inline record sheet holds.
const MAX_ROWS: usize = 120;

/// A question cut into its rule paragraphs and its block of rows.
pub(super) struct Doc<'a> {
    pub(super) prose: Vec<Vec<&'a str>>,
    pub(super) rows: Vec<&'a str>,
}

/// Whether a line closes the way a sentence or a list heading does.
fn closed(line: &str) -> bool {
    line.ends_with(['.', ':', ';', '?', '!', ','])
}

/// The text of a list item without its bullet or its number.
fn unlisted(line: &str) -> &str {
    let found =
        re!(r"^(?:[-*] +|\d{1,2}[.)] +|[a-h]\) +|\((?:[a-z]|[ivx]{1,4}|\d{1,2})\) +)").find(line);
    line.get(found.map_or(0, |m| m.end())..).unwrap_or(line)
}

/// Whether a whole line only greets the reader, signs off or heads what
/// comes under it.
fn courtesy(line: &str) -> bool {
    re!(r"^(?i:(?:the )?(?:order|ordering|ranking|rules?|steps|scoring|points|output|input|reply|answer|goal|task|format|definitions|data|notes?|tie-?breaks?|template|records|breaks|pay|request|question|background|context|details)):$").is_match(line) ||
    re!(r"^(?i:(?:hi|hello|hey|dear|good (?:morning|afternoon|evening))(?: [a-z'.]+){0,4}[,!.]?|(?:many )?(?:thanks|thank you|cheers)(?: (?:a lot|again|in advance|so much|very much))?[,!.]?(?: [a-z]+[,.!]?)?|(?:kind |best )?(?:regards|wishes)[,.]?(?: [a-z]+[.]?)?)$")
        .is_match(line)
}

/// A run of rows without the list or table dressing they all share.
fn undressed<'a>(run: &[&'a str]) -> Vec<&'a str> {
    let mut rows: Vec<&str> = run.to_vec();
    // A drawn table: bars at both ends and a ruled line under the header.
    if rows
        .iter()
        .all(|r| r.len() > 2 && r.starts_with('|') && r.ends_with('|'))
    {
        rows = rows
            .iter()
            .filter(|r| r.bytes().any(|b| !b"|-: ".contains(&b)))
            .filter_map(|r| r.get(1..r.len() - 1))
            .map(str::trim)
            .collect();
    }
    let bulleted = rows
        .iter()
        .all(|r| r.starts_with("- ") || r.starts_with("* "));
    let numbered = rows.iter().enumerate().all(|(i, r)| {
        re!(r"^(\d{1,3})[.)] ")
            .captures(r)
            .and_then(|c| c.get(1)?.as_str().parse::<usize>().ok())
            == Some(i + 1)
    });
    if bulleted || numbered {
        rows = rows.iter().map(|r| unlisted(r).trim()).collect();
    }
    rows
}

impl<'a> Doc<'a> {
    pub(super) fn read(task: &'a str) -> Option<Self> {
        let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
        for line in task.lines() {
            let line = line.trim();
            if line.is_empty() {
                if blocks.last().is_some_and(|b| !b.is_empty()) {
                    blocks.push(Vec::new());
                }
            } else if let Some(block) = blocks.last_mut() {
                block.push(line);
            }
        }
        if blocks.last().is_some_and(Vec::is_empty) {
            blocks.pop();
        }
        // The records are the longest run of lines that do not close like
        // sentences; of two equal runs the later one.
        let mut best: Option<(usize, usize, usize)> = None;
        for (b, block) in blocks.iter().enumerate() {
            let mut start = 0;
            while start < block.len() {
                let len = block
                    .iter()
                    .skip(start)
                    .take_while(|line| !closed(line))
                    .count();
                if len >= 2 && best.is_none_or(|(_, _, most)| len >= most) {
                    best = Some((b, start, len));
                }
                start += len.max(1);
            }
        }
        let Some((b, start, len)) = best else {
            // A single record still closes the question.
            let rows = blocks.pop()?;
            return (!blocks.is_empty() && !rows.is_empty() && rows.len() <= MAX_ROWS).then_some(
                Self {
                    prose: blocks,
                    rows,
                },
            );
        };
        let mut prose: Vec<Vec<&str>> = Vec::new();
        let mut rows = Vec::new();
        for (i, block) in blocks.into_iter().enumerate() {
            if i != b {
                prose.push(block);
                continue;
            }
            let before: Vec<&str> = block.iter().take(start).copied().collect();
            let after: Vec<&str> = block.iter().skip(start + len).copied().collect();
            rows = undressed(block.get(start..start + len)?);
            for part in [before, after] {
                if !part.is_empty() {
                    prose.push(part);
                }
            }
        }
        if prose.is_empty() || rows.is_empty() || rows.len() > MAX_ROWS {
            return None;
        }
        Some(Self { prose, rows })
    }

    /// As `sentences`, with list items and headings read as plain
    /// statements: no bullet, no item number, no question label.
    pub(super) fn statements(&self) -> Vec<&'a str> {
        self.listed_statements()
            .into_iter()
            .map(|(s, _)| s)
            .collect()
    }

    /// The statements, each with whether it stands in a list item.
    pub(super) fn listed_statements(&self) -> Vec<(&'a str, bool)> {
        let mut out = Vec::new();
        for whole in self.prose.iter().flatten() {
            if courtesy(whole) {
                continue;
            }
            let mut line = unlisted(whole);
            let listed = line.len() < whole.len();
            let label = re!(
                r"^(?i:question|task|exercise|problem|part|rule|step|note) ?(?:\d{1,2}|\([a-z0-9]{1,3}\))?(?:[.:]? +|[.:]?$)"
            );
            if let Some(m) = label.find(line) {
                // A bare label word opens ordinary sentences as well.
                if m.as_str()
                    .bytes()
                    .any(|b| b.is_ascii_digit() || b == b'(' || b == b':')
                {
                    line = line.get(m.end()..).unwrap_or(line);
                }
            }
            let mut pieces = Vec::new();
            for piece in re!(r" ?[\[(]\d{1,2} marks?[\])]").split(line) {
                split_sentences(piece, &mut pieces);
            }
            out.extend(pieces.into_iter().map(|piece| (piece, listed)));
        }
        out
    }
}

/// Cuts a line at sentence ends and at semicolons that close a clause.
/// A full stop inside a number or a file name is not followed by a space,
/// and a semicolon that stands for a field separator has a space before it.
pub(super) fn split_sentences<'a>(line: &'a str, out: &mut Vec<&'a str>) {
    let bytes = line.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let before_gap = bytes.get(i + 1).is_none_or(|n| *n == b' ');
        // A full stop after a short form such as "e.g." ends nothing.
        let short = b == b'.'
            && line
                .get(start..i)
                .and_then(|text| text.rsplit([' ', '(']).next())
                .is_some_and(|word| {
                    [
                        "e.g", "i.e", "etc", "vs", "v", "cf", "approx", "mr", "mrs", "ms", "dr",
                    ]
                    .iter()
                    .any(|s| word.eq_ignore_ascii_case(s))
                });
        let ends = match b {
            b'.' => before_gap && !short,
            b'?' | b'!' => before_gap,
            b';' => before_gap && i > 0 && bytes.get(i - 1).is_some_and(|p| *p != b' '),
            _ => false,
        };
        // A sentence may close inside brackets: "(... if that helps.) How".
        let bracketed = matches!(b, b'.' | b'?' | b'!')
            && bytes.get(i + 1) == Some(&b')')
            && bytes.get(i + 2).is_none_or(|n| *n == b' ');
        if ends || bracketed {
            push_sentence(line.get(start..i), out);
            start = i + 1 + usize::from(bracketed);
        }
    }
    push_sentence(line.get(start..), out);
}

fn push_sentence<'a>(piece: Option<&'a str>, out: &mut Vec<&'a str>) {
    if let Some(piece) = piece {
        let piece = piece.trim().trim_end_matches(':').trim_end();
        if !piece.is_empty() {
            out.push(piece);
        }
    }
}
