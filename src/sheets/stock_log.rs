//! The stock list, its log and which way each kind of move goes.

use super::talk::talks;
use super::{same, Page, Prose};

pub(super) enum Entry<'a> {
    One(&'a str, &'a str, i128),
    Move(&'a str, &'a str, &'a str, i128),
}

pub(super) struct Book<'a> {
    /// (label, item and figure pairs) of the two lists, opening first.
    pub(super) lists: Vec<List<'a>>,
    pub(super) log: Vec<Entry<'a>>,
    pub(super) rest: Vec<&'a str>,
}

/// A label with the items and figures after it.
pub(super) type List<'a> = (&'a str, Vec<(&'a str, i128)>);

/// A line such as "Opening: bolt=120, hinge=45".
pub(super) fn listed(line: &str) -> Option<List<'_>> {
    let (label, body) = line.split_once(':')?;
    if talks(label) || super::talk::turning(label) {
        return None;
    }
    let pair = re!(r"(?-u)^([A-Za-z](?:[A-Za-z0-9_-]{0,22}[A-Za-z0-9])?) ?[=:] ?(\d{1,7})$");
    let mut out = Vec::new();
    for part in body.trim().trim_end_matches('.').split([',', ';']) {
        let c = pair.captures(part.trim())?;
        out.push((c.get(1)?.as_str(), c.get(2)?.as_str().parse().ok()?));
    }
    (out.len() >= 2 && label.len() <= 60).then_some((label.trim(), out))
}

/// A list that ends a line of talk: "... come right. At Easter we had: a=1, b=2".
pub(super) fn trailing(line: &str) -> Option<(&str, List<'_>)> {
    let (before, _) = line.rsplit_once(':')?;
    let stop = before.rfind(['.', '?', '!'])?;
    let (talk, rest) = line.split_at_checked(stop + 1)?;
    listed(rest.trim()).map(|list| (talk, list))
}

pub(super) fn book<'a>(page: &'a Page) -> Option<Book<'a>> {
    let one = re!(
        r"(?-u)^([A-Z][A-Z_-]{1,11}):? +([A-Za-z](?:[A-Za-z0-9_-]{0,22}[A-Za-z0-9])?) +(\d{1,7})$"
    );
    let moved = re!(
        r"(?-u)^([A-Z][A-Z_-]{1,11}):? +([A-Za-z](?:[A-Za-z0-9_-]{0,22}[A-Za-z0-9])?) ?(?:->|=>|>| to ) ?([A-Za-z](?:[A-Za-z0-9_-]{0,22}[A-Za-z0-9])?) +(\d{1,7})$"
    );
    let mut out = Book {
        lists: Vec::new(),
        log: Vec::new(),
        rest: Vec::new(),
    };
    // Where the log stands among the lists, to tell opening from count.
    let mut log_after = None;
    for line in &page.lines {
        let text = |c: &regex::Captures<'a>, i: usize| c.get(i).map_or("", |m| m.as_str());
        if let Some(c) = moved.captures(line) {
            out.log.push(Entry::Move(
                text(&c, 1),
                text(&c, 2),
                text(&c, 3),
                text(&c, 4).parse().ok()?,
            ));
        } else if let Some(c) = one.captures(line) {
            out.log.push(Entry::One(
                text(&c, 1),
                text(&c, 2),
                text(&c, 3).parse().ok()?,
            ));
        } else if let Some(list) = listed(line) {
            out.lists.push(list);
            continue;
        } else if let Some((talk, list)) = trailing(line) {
            out.rest.push(talk);
            out.lists.push(list);
            continue;
        } else {
            out.rest.push(line);
            continue;
        }
        log_after.get_or_insert(out.lists.len());
    }
    let begins = |label: &str| {
        re!(r"(?i-u)\b(?:opening|open|start\w*|begin\w*|initial|original)\b").is_match(label)
    };
    let [(first, _), (second, _)] = &out.lists[..] else {
        return None;
    };
    match (log_after?, begins(first), begins(second)) {
        (1, _, false) => {}
        (0 | 2, true, false) => {}
        (0 | 2, false, true) => out.lists.swap(0, 1),
        _ => return None,
    }
    ((2..=200).contains(&out.log.len())).then_some(out)
}

/// What the wording says a code does to the stock: up, down, or not clear.
pub(super) fn direction(text: &str) -> Option<bool> {
    const UP: [&str; 41] = [
        "plus",
        "add",
        "adds",
        "added",
        "adding",
        "in",
        "into",
        "received",
        "receive",
        "receives",
        "bought",
        "buy",
        "came",
        "come",
        "comes",
        "arrive",
        "arrives",
        "arrived",
        "arriving",
        "got",
        "delivery",
        "delivered",
        "delivers",
        "back",
        "returned",
        "returns",
        "return",
        "increase",
        "increases",
        "increased",
        "raises",
        "restock",
        "restocked",
        "restocks",
        "gain",
        "gains",
        "more",
        "new",
        "replenish",
        "incoming",
        "onto",
    ];
    const DOWN: [&str; 52] = [
        "remove",
        "removes",
        "removed",
        "removing",
        "out",
        "sold",
        "sale",
        "sells",
        "sell",
        "used",
        "use",
        "uses",
        "take",
        "takes",
        "took",
        "taken",
        "off",
        "dispatched",
        "issued",
        "handed",
        "thrown",
        "threw",
        "written",
        "bin",
        "binned",
        "lost",
        "loss",
        "scrap",
        "scrapped",
        "broke",
        "broken",
        "damaged",
        "decrease",
        "decreases",
        "reduces",
        "reduce",
        "reduced",
        "less",
        "minus",
        "subtract",
        "subtracts",
        "deduct",
        "deducts",
        "leave",
        "leaves",
        "left",
        "gone",
        "away",
        "shipped",
        "consumed",
        "discarded",
        "wasted",
    ];
    // Two-word turns say more than their words do apart: "handed back".
    let back = re!(
        r"(?-u)\b(?:hand\w*|put|puts|came|come|comes|brought|given|gave|sent|go|goes|went|taken|took) back\b|\bback (?:in|into|on|onto|to)\b|\badded back\b|\bchecked in\b|\b(?:go|goes|going|puts?|brings?|push\w*|moves?) (?:\w+ ){0,2}up\b"
    )
    .is_match(text);
    let away = re!(
        r"(?-u)\b(?:hand\w*|given|gave|sent|took|taken|take|takes|thrown|threw|went|go|goes) (?:out|off|away)\b|\bwritten off\b|\bchecked out\b|\b(?:go|goes|going|puts?|brings?|push\w*|moves?|comes?) (?:\w+ ){0,2}down\b"
    )
    .is_match(text);
    if back != away {
        return Some(back);
    }
    // "IN: +n"
    if let Some(c) = re!(r"(?-u)^ ?[:=]? ?([+-]) ?(?:n|\d+|qty|units)?$").captures(text.trim_end())
    {
        return Some(c.get(1).is_some_and(|m| m.as_str() == "+"));
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .collect();
    let (mut up, mut down) = (false, false);
    for (i, word) in words.iter().enumerate() {
        // "sold units", "issued ones": the word says which units, not what happens.
        let of_units = matches!(
            words.get(i + 1).copied(),
            Some("units" | "unit" | "ones" | "items" | "stock" | "goods" | "pieces")
        ) && (word.ends_with("ed")
            || word.ends_with("en")
            || ["sold", "lost", "new"].contains(word));
        if of_units {
            continue;
        }
        up |= UP.contains(word);
        down |= DOWN.contains(word);
    }
    (up != down).then_some(up)
}

/// Reads the direction of every plain code from the sentences that name it.
/// Touches those sentences.
pub(super) fn directions<'a>(
    prose: &Prose,
    codes: &[&'a str],
    moves: &[&str],
) -> Option<Vec<(&'a str, Option<bool>)>> {
    let mut out: Vec<(&str, Option<bool>)> = codes.iter().map(|c| (*c, None)).collect();
    let mut clash: Vec<&str> = Vec::new();
    for s in &prose.sents {
        let mut found: Vec<(usize, usize, &str)> = Vec::new();
        let bytes = s.raw.as_bytes();
        for code in codes.iter().chain(moves) {
            for (at, _) in s.raw.match_indices(code) {
                let edge = |i: Option<usize>| {
                    i.and_then(|i| bytes.get(i))
                        .is_none_or(|b| !b.is_ascii_alphanumeric())
                };
                if edge(at.checked_sub(1)) && edge(Some(at + code.len())) {
                    found.push((at, at + code.len(), code));
                }
            }
        }
        if found.is_empty() {
            continue;
        }
        found.sort_unstable();
        // "IN and RETURN add": codes in a list share what is said of the list.
        let next = |k: usize| -> usize {
            let mut end = k;
            while let (Some(a), Some(b)) = (found.get(end), found.get(end + 1)) {
                let gap = s.text(a.1, b.0);
                if !re!(r"(?-u)^(?: \([a-z0-9 ,.'-]*\))?(?:,|/| and| or| &|, and| and also)? ?(?:the )?$").is_match(gap) {
                    break;
                }
                end += 1;
            }
            end
        };
        // "Stock goes up with IN and down with SOLD": the words come first.
        let place = re!(r"(?-u)\bin (?:the|our|this|my) [a-z]+\b");
        let ahead = |text: &str| direction(&place.replace_all(text, ""));
        let leads = found
            .first()
            .is_some_and(|f| ahead(s.text(0, f.0)).is_some())
            && found
                .last()
                .is_some_and(|f| direction(s.text(f.1, s.low.len())).is_none());
        for (k, (from, end, code)) in found.iter().enumerate() {
            s.mark(*from, *end);
            let said = if leads {
                let first = (0..=k).find(|&j| next(j) >= k).unwrap_or(k);
                let start = first
                    .checked_sub(1)
                    .and_then(|j| found.get(j))
                    .map_or(0, |f| f.1);
                direction(s.text(start, found.get(first).map_or(0, |f| f.0)))
            } else {
                let last = next(k);
                let start = found.get(last).map_or(*end, |f| f.1);
                let to = found.get(last + 1).map_or(s.low.len(), |f| f.0);
                // Words in brackets right behind a code are about that code.
                re!(r"(?-u)^ \(([a-z0-9 ,.'-]*)\)")
                    .captures(s.text(*end, to.max(*end)))
                    .and_then(|c| direction(c.get(1).map_or("", |m| m.as_str())))
                    .or_else(|| direction(s.text(start, to)))
            };
            // "ADJ a->b n: take n off a and put it on b", never the other way.
            if moves.contains(code) {
                let rest = s.low.get(*end..).unwrap_or("");
                if let Some(c) =
                    re!(r"(?-u)^[ (:=-]*([a-z][a-z0-9]*) ?(?:-+>|=>|>|to|into) ?([a-z][a-z0-9]*)\b")
                        .captures(rest)
                {
                    let part = |i: usize| c.get(i).map_or("", |m| m.as_str());
                    let tail = rest.get(c.get(0).map_or(0, |m| m.end())..).unwrap_or("");
                    let words: Vec<&str> = tail
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .filter(|w| !w.is_empty())
                        .collect();
                    let turned = words.windows(2).any(|pair| {
                        let [before, name] = pair else { return false };
                        ["off", "from"].contains(before) && *name == part(2)
                            || ["on", "onto", "into", "to"].contains(before) && *name == part(1)
                    });
                    if part(1) != part(2) && turned {
                        return None;
                    }
                }
            }
            if said.is_some() || moves.contains(code) {
                s.vouch();
            }
            if let Some(slot) = out.iter_mut().find(|(c, _)| c == code) {
                match (slot.1, said) {
                    (Some(a), Some(b)) if a != b => clash.push(code),
                    (None, Some(_)) => slot.1 = said,
                    _ => {}
                }
            }
        }
        s.takes(re!(
            r"(?-u)\b(?:remov\w+|subtract\w*|deduct\w*|discard\w*|drop\w*)\b"
        ));
        s.touch(&[
            "wrong", "wrongly", "mistake", "error", "swap", "swapped", "scrapped",
        ]);
    }
    for (code, way) in &mut out {
        if clash.contains(code) {
            *way = None;
        }
    }
    Some(out)
}

/// The lowercase words of a label that the other label lacks.
pub(super) fn own(label: &str, other: &str) -> Vec<String> {
    fn words(text: &str) -> Vec<String> {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .map(str::to_ascii_lowercase)
            .filter(|w| {
                w.len() > 2
                    && ![
                        "the", "and", "for", "our", "this", "that", "with", "from", "what", "are",
                        "was", "were", "has", "have", "now", "per", "each", "its", "their",
                    ]
                    .contains(&w.as_str())
            })
            .collect()
    }
    let theirs = words(other);
    words(label)
        .into_iter()
        .filter(|w| !theirs.contains(w))
        .collect()
}

/// Whether the difference is the count less the worked-out figure (true),
/// or the other way round. Marks the words.
pub(super) fn count_first(prose: &Prose, opening: &str, count: &str) -> Option<bool> {
    let (counted, booked) = (own(count, opening), own(opening, count));
    let side = |text: &str| -> (bool, bool) {
        let words: Vec<&str> = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        // The lists' own labels say most; the usual words only without them.
        let own = (
            words.iter().any(|w| counted.iter().any(|c| same(c, w))),
            words.iter().any(|w| booked.iter().any(|c| same(c, w))),
        );
        let worked = words.iter().any(|w| {
            [
                "expected",
                "computed",
                "calculated",
                "worked",
                "should",
                "ought",
                "predicted",
                "derived",
                "theoretical",
                "reckoned",
                "your",
            ]
            .contains(w)
        });
        if worked {
            return (false, true);
        }
        if own.0 != own.1 {
            return own;
        }
        (
            words.iter().any(|w| {
                [
                    "count", "counted", "shelf", "shelves", "physical", "actual", "hand", "found",
                    "real",
                ]
                .contains(w)
            }),
            words.iter().any(|w| {
                [
                    "expected",
                    "computed",
                    "calculated",
                    "book",
                    "log",
                    "figure",
                    "worked",
                    "should",
                    "system",
                    "record",
                    "records",
                    "your",
                    "predicted",
                    "derived",
                    "theoretical",
                    "running",
                    "reckoned",
                ]
                .contains(w)
            }),
        )
    };
    let mut out: Option<bool> = None;
    for s in &prose.sents {
        let spans: Vec<(usize, usize, bool)> = re!(r"(?-u)\bminus\b|\bless\b| - | take away ")
            .find_iter(&s.low)
            .map(|m| (m.start(), m.end(), true))
            .chain(
                re!(r"(?-u)\bsubtract\w*\b|\btake\b|\bdeduct\w*\b")
                    .find_iter(&s.low)
                    .map(|m| (m.start(), m.end(), false)),
            )
            .collect();
        for (from, to, infix) in spans {
            let (left, right) = if infix {
                let (start, end) = s.clause(from);
                (
                    s.text(start.max(from.saturating_sub(40)), from),
                    s.text(to, end.min(to + 40)),
                )
            } else {
                // "subtract the figure from the count": the count is what is kept.
                let rest = s.text(to, s.low.len());
                let Some((taken, kept)) = rest.split_once(" from ") else {
                    continue;
                };
                (kept, taken)
            };
            let (l, r) = (side(left), side(right));
            let way = match (l, r) {
                ((true, false), (false, _)) | ((true, false), (true, true)) => true,
                ((false, true), (true, false)) => false,
                _ => continue,
            };
            if out.is_some_and(|o| o != way) {
                return None;
            }
            out = Some(way);
            s.mark(from, to);
            s.touch(&["from", "less", "away"]);
        }
    }
    out
}
