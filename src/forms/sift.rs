//! Parts of the regrouping reader: its word lists, the direction of a
//! sort said in words of age or time, and a filter read by its roles.

use super::read::Page;

/// Whether the words between a verb and its condition leave it unchanged.
pub(super) fn harmless(words: Option<&str>) -> bool {
    words.is_none_or(|w| {
        !w.split(' ').any(|word| {
            [
                "not", "no", "never", "without", "except", "but", "only", "non",
            ]
            .contains(&word)
        })
    })
}

pub(super) const VALUE_WORDS: &[&str] = &[
    "under",
    "value",
    "goes",
    "go",
    "key",
    "hold",
    "holds",
    "holding",
    "contains",
    "containing",
    "made",
    "consisting",
    "consists",
    "inside",
    "mapped",
    "maps",
    "map",
    "should",
    "must",
    "sits",
    "sit",
    "belongs",
    "belong",
    "exactly",
    "these",
    "following",
    "pair",
    "member",
    "entry",
];

pub(super) const INTRO_WORDS: &[&str] = &[
    "list",
    "system",
    "software",
    "tool",
    "table",
    "sheet",
    "roster",
    "data",
    "records",
    "file",
    "import",
    "app",
    "use",
    "used",
    "load",
    "loaded",
    "below",
    "following",
    "feed",
    "ready",
];

/// Words a clause may use around the value and the verb of a filter.
const FILTER_WORDS: &[&str] = &[
    "marked",
    "flagged",
    "listed",
    "shown",
    "recorded",
    "tagged",
    "labelled",
    "labeled",
    "column",
    "field",
    "whose",
    "where",
    "with",
    "must",
    "should",
    "be",
    "only",
    "people",
    "row",
    "entry",
    "record",
    "anyone",
    "everyone",
    "anybody",
    "everybody",
    "those",
    "ones",
    "line",
    "item",
    "member",
    "value",
    "reads",
    "says",
    "showing",
    "having",
    "altogether",
    "entirely",
    "completely",
    "output",
    "result",
];

/// The column, value, whether rows with the value are the ones kept, and
/// whether the clause spoke of dropping.
pub(super) type Filter<'a> = (usize, &'a str, bool, bool);

/// A filter said in some other shape: the one value of the table that the
/// prose names, in a clause that drops the rows marked with it or keeps
/// only those. `Some(None)` when the prose names no value.
pub(super) fn loose_filter<'a>(
    page: &mut Page,
    header: &[&'a str],
    body: &[Vec<&'a str>],
) -> Option<Option<Filter<'a>>> {
    let mut found: Vec<(usize, usize, usize, &'a str)> = Vec::new();
    for column in 0..header.len() {
        let mut seen: Vec<&str> = Vec::new();
        for value in body.iter().filter_map(|row| row.get(column).copied()) {
            let wordy = value.len() >= 2
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'_');
            if !wordy || seen.contains(&value) {
                continue;
            }
            seen.push(value);
            for at in 0..page.len() {
                let text = page.text(at);
                for (pos, _) in text.match_indices(value) {
                    let end = pos + value.len();
                    let edge = |i: Option<usize>| {
                        i.and_then(|i| text.as_bytes().get(i))
                            .is_none_or(|b| !b.is_ascii_alphanumeric())
                    };
                    if edge(pos.checked_sub(1)) && edge(Some(end)) && page.is_unread(at, pos, end) {
                        found.push((at, pos, column, value));
                    }
                }
            }
        }
    }
    let (at, pos, column, value) = match found.as_slice() {
        [] => return Some(None),
        [one] => *one,
        _ => return None,
    };
    let text = page.text(at);
    let lo = text.get(..pos)?.rfind(", ").map_or(0, |i| i + 2);
    let hi = text.get(pos..)?.find(", ").map_or(text.len(), |i| pos + i);
    let clause = text.get(lo..hi)?;
    // A denial counts only where it stands right before the value.
    let head = text.get(lo..pos)?.to_ascii_lowercase();
    let denial = [
        "anything other than ",
        "something other than ",
        "anything but ",
        "anything except ",
        "not equal to ",
        "different from ",
        "other than ",
        "is not ",
        "are not ",
        "isn't ",
        "aren't ",
        "not ",
    ]
    .iter()
    .find(|d| head.ends_with(**d));
    let negated = denial.is_some();
    page.mark(at, pos - denial.map_or(0, |d| d.len()), pos + value.len());
    // One verb says whether such rows go or are the only ones that stay.
    let drops: Vec<_> = re!(r"(?i)\b(?:(?:leave|leaves|leaving|left|filter|filtered|take|taken|taking|strip|stripped) (?:(?:it|them|those|these|that|such) )?out|omit(?:ted|s)?|drop(?:ped|s)?|exclude[ds]?|skip(?:ped|s)?|ignore[ds]?|remove[ds]?|discard(?:ed|s)?|disregard(?:ed|s)?|(?:do|does|should|must|will|shall) not (?:belong|appear|go|count|feature|show up)|(?:are|is) not (?:to be )?(?:included|listed|shown|kept|wanted|output))\b")
        .find_iter(clause)
        .collect();
    let dropping = match drops.as_slice() {
        [verb] => {
            page.mark(at, lo + verb.start(), lo + verb.end());
            true
        }
        [] => {
            let keeps: Vec<_> = re!(r"(?i)\b(?:keep|kept|keeps|include[ds]?|retain(?:ed|s)?|stay|stays|remain|remains|wanted|go(?:es)? in(?:to)?)\b")
                .find_iter(clause)
                .collect();
            let [verb] = keeps.as_slice() else {
                return None;
            };
            if !re!(r"(?i)\bonly\b").is_match(clause) {
                return None;
            }
            page.mark(at, lo + verb.start(), lo + verb.end());
            false
        }
        _ => return None,
    };
    // No other column may be drawn into the condition.
    let lower = clause.to_ascii_lowercase();
    let named = |name: &str| {
        let name = name.to_ascii_lowercase();
        lower
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|word| word == name)
    };
    if header
        .iter()
        .enumerate()
        .any(|(i, name)| i != column && named(name))
    {
        return None;
    }
    let own = header.get(column)?.to_ascii_lowercase();
    if !page.bag_clause(at, pos, &[], FILTER_WORDS, &[&own], 1) {
        return None;
    }
    Some(Some((column, value, dropping == negated, dropping)))
}

/// A direction said with a word of age or time, which only has a meaning
/// when the column is an age or a date: whether it is downward, and how
/// much text it took.
pub(super) fn aged_way(column: &str, text: &str) -> Option<(bool, usize)> {
    let said = re!(r"(?i)^,? ?(?:with )?(?:the )?(oldest|youngest|newest|latest|earliest|most recent) (?:first|at the top|on top)\b").captures(text)?;
    let word = said.get(1)?.as_str().to_ascii_lowercase();
    let column = column.to_ascii_lowercase();
    let dated = [
        "date", "year", "time", "day", "born", "joined", "added", "created",
    ]
    .iter()
    .any(|part| column.contains(part));
    let down = match (word.as_str(), column == "age", dated) {
        ("oldest", true, _) => true,
        ("youngest", true, _) => false,
        ("oldest" | "earliest", false, true) => false,
        ("newest" | "latest" | "most recent", false, true) => true,
        _ => return None,
    };
    Some((down, said.get(0)?.end()))
}

/// Words that give a sort its direction; one left unread would mean the
/// order was guessed.
pub(super) const ORDER_WORDS: &[&str] = &[
    "largest",
    "smallest",
    "highest",
    "lowest",
    "biggest",
    "greatest",
    "least",
    "most",
    "fewest",
    "best",
    "worst",
    "newest",
    "oldest",
    "latest",
    "earliest",
    "ascending",
    "descending",
    "increasing",
    "decreasing",
    "reverse",
    "reversed",
    "backwards",
    "upwards",
    "downwards",
    "rising",
    "falling",
];
