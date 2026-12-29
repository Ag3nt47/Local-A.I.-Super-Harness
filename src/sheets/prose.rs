//! The wording around the tables, sentence by sentence.

use super::guard_words::hypothetical;
use super::{talk, Kind, Page, Sent};

pub(super) struct Prose {
    pub sents: Vec<Sent>,
}

/// Cuts a leading list marker off a line: a bullet, "2.", "(b)", "Step 3.",
/// "Rule C:", "Q7.", "R1.".
fn marker(line: &str) -> (&str, &str) {
    let pattern = re!(
        r"(?i-u)^(?:[-*] +|\(?(\d{1,2}|[a-h]|i{1,3}|iv|v)[.)] +|(?:step|rule|question|problem|exercise|task|part|stage|note) (\d{1,2}|[a-h])[.:)]? +|([a-z]\d{1,2})[.:)] +|(?:measure|match|test|check|criterion|condition|result|output|input|number|figure|value|point|key|tie|filter|sort|requirement|answer|limit) (\d{1,2}): +)"
    );
    match pattern.captures(line) {
        Some(c) => {
            let label = (1..=4).find_map(|i| c.get(i)).map_or("-", |m| m.as_str());
            let rest = line.get(c.get(0).map_or(0, |m| m.end())..).unwrap_or("");
            (label, rest)
        }
        None => ("", line),
    }
}

impl Prose {
    /// Every line is a paragraph; sentences end at a full stop, a question
    /// mark, an exclamation mark or a semicolon.
    pub(super) fn new<'l>(lines: impl Iterator<Item = &'l str>) -> Option<Prose> {
        let mut sents = Vec::new();
        for line in lines {
            let (label, text) = marker(line.trim());
            let bytes = text.as_bytes();
            let from = sents.len();
            let mut start = 0;
            for (i, &b) in bytes.iter().enumerate() {
                let end = bytes
                    .get(i + 1)
                    .is_none_or(|n| n.is_ascii_whitespace() || matches!(n, b'"' | b')' | b'\''));
                let colon = b == b':' && end && talk::colon_ends(text, i);
                if b == b' ' && talk::runs_on(text, i) {
                    push(
                        &mut sents,
                        text.get(start..i).unwrap_or(""),
                        false,
                        false,
                        label,
                    );
                    start = i + 1;
                    continue;
                }
                if !colon && (!end || !matches!(b, b'.' | b'?' | b'!' | b';')) {
                    continue;
                }
                let piece = text.get(start..i).unwrap_or("");
                if b == b'.' && shortened(piece) && !talk::colon_ends(text, i) {
                    continue;
                }
                push(&mut sents, piece, b == b'?', false, label);
                start = i + 1;
            }
            push(
                &mut sents,
                text.get(start..).unwrap_or(""),
                false,
                start == 0,
                label,
            );
            if let Some((lead, _)) = text.split_once(": ") {
                if lead.len() <= 40 && !lead.contains(['.', ';']) {
                    for s in sents.iter_mut().skip(from) {
                        s.lead = lead.to_ascii_lowercase();
                    }
                }
            }
        }
        (!sents.is_empty() && sents.len() <= 60).then_some(Prose { sents })
    }

    pub(super) fn hypothetical(&self) -> bool {
        // A sentence that names a day to reckon with may say "as if it had been paid then".
        self.sents.iter().filter(|s| s.nums.iter().all(|n| n.kind != Kind::Date)).any(|s| {
            hypothetical().find_iter(&s.low).any(|m| s.free(m.start(), m.end()))
                || re!(r"(?-u)\bwould be\b").is_match(&s.low)
                    && !re!(r"(?-u)\bwould be (?:perfect|ideal|great|grateful|glad|good|fine|lovely|helpful|nice|enough|best|handy|useful|welcome|appreciated|wonderful|unfair|unkind|silly|a shame|a pity|easier|simpler|quicker|safer|wise|sensible|a (?:\w+ )?(?:help|relief|favour|favor|kindness))\b").is_match(&s.low)
        })
    }
}

fn shortened(piece: &str) -> bool {
    let last = piece
        .rsplit(|c: char| c.is_ascii_whitespace() || c == '(')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        last.as_str(),
        "e.g"
            | "i.e"
            | "d.p"
            | "etc"
            | "approx"
            | "st"
            | "dr"
            | "mr"
            | "mrs"
            | "ms"
            | "co"
            | "vs"
            | "inc"
            | "ltd"
            | "eg"
            | "ie"
    )
}

fn push(sents: &mut Vec<Sent>, piece: &str, ask: bool, heading: bool, label: &str) {
    let piece = piece
        .trim()
        .trim_end_matches([':', ',', '.'])
        .trim_matches(['"', ' ']);
    let words: Vec<&str> = piece.split_whitespace().collect();
    if !words.is_empty() && piece.bytes().any(|b| b.is_ascii_alphanumeric()) {
        sents.push(Sent::new(&words.join(" "), ask, heading, label));
    }
}

/// The whole prose of a page whose data all sits in tables.
pub(super) fn prose_of(page: &Page) -> Option<Prose> {
    prose_from(page.lines.iter().copied())
}

/// The wording in these lines, unless it asks what would happen under other
/// rules.
pub(super) fn prose_from<'l>(lines: impl Iterator<Item = &'l str>) -> Option<Prose> {
    let prose = Prose::new(lines.filter(|l| !l.is_empty()))?;
    prose.idioms();
    if prose.hypothetical() {
        return None;
    }
    Some(prose)
}
