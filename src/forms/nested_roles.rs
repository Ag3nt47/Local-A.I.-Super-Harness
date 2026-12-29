//! The regrouping rules read by role: the keys of the inner objects, the
//! column the rows are grouped by, the one status kept or dropped, the
//! order inside a group and what becomes of a group left empty.

use super::nested::Rules;
use super::read::Page;
use super::roles::{
    echo_header, goal_talk, holds_phrase, idioms, json_reply, layout_talk, Shape, REPLY_NOISE,
    TURNS,
};
use super::{count, Doc};

/// What such a question is about.
const SUBJECT: &[&str] = &["export", "level", "json", "keys", "structure", "nested"];

/// Words that would change which rows are listed or how.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "duplicate", "duplicates", "unique", "distinct", "top", "bottom", "newest", "oldest",
    "total", "sum", "rename", "renamed", "nested", "flatten", "merge", "merged", "uppercase",
    "lowercase", "null", "blank",
];

/// Words of the sentences that describe the shape of the reply.
#[rustfmt::skip]
const SHAPE_NOISE: &[&str] = &[
    "represented", "two", "others", "both", "single", "exactly", "each", "every", "under",
    "inside", "within", "where", "whose", "must", "should", "top", "then", "nested", "when",
];

/// Words around the status that decides whether a row is listed.
#[rustfmt::skip]
const FILTER_NOISE: &[&str] = &[
    "represented", "anybody", "somebody", "only", "anything", "anyone", "everyone", "else",
    "must", "should", "if", "whose", "where", "when", "all", "other", "others", "any",
    "entirely", "completely", "altogether", "exported", "included", "include", "includes",
    "including",
];

/// Words of the clause about a group that ends up empty.
#[rustfmt::skip]
const EMPTY_NOISE: &[&str] = &[
    "no", "nobody", "none", "exclusion", "exclusions", "itself", "well", "been", "nothing", "empty",
    "any", "all", "left", "remaining", "after", "without", "if", "then", "must", "should", "at",
    "when", "where", "whose", "ends", "paid", "more", "longer", "entirely", "completely",
    "altogether", "either", "too",
];

/// A verb that sends rows or groups out of the reply.
macro_rules! dropping {
    () => {
        r"(?i)(?:\b(?:skip(?:s|ped|ping)?|ignor(?:e|es|ed|ing)|exclud(?:e|es|ed|ing)|omit(?:s|ted|ting)?|drop(?:s|ped|ping)?|discard(?:s|ed|ing)?|disregard(?:s|ed|ing)?|remov(?:e|es|ed|ing))|\b(?:leave|leaves|leaving|left|filter|filtered|take|taken|strip|stripped)\b[^.;,]{0,30}?\bout|\bleave (?:it|them|that one|those) off|(?:\bnot|\bnever|\b[a-z]+n't)\b[^.,;]{0,25}?\b(?:put|includ(?:e|ed)|appear|belong|go|show|shown|list|listed|export(?:ed)?|output|keep|kept|present|feature|wanted|written|write|mention(?:ed)?|given|there|carried|copied|turn up|listed|needed|shown up))\b"
    };
}

/// Where the words of a header name stand in a text, singular or plural.
fn named(text: &str, column: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let name = column.to_ascii_lowercase().replace('_', " ");
    holds_phrase(&lower, &name)
        || holds_phrase(&lower, &format!("{name}s"))
        || name.ends_with('s') && holds_phrase(&lower, &format!("{name}es"))
}

/// The direction every ordering phrase of a sentence agrees on.
fn direction(text: &str) -> Option<bool> {
    let low = |w: &str| {
        ["smallest", "lowest", "low", "least", "fewest", "shortest"]
            .iter()
            .any(|l| w.eq_ignore_ascii_case(l))
    };
    let mut found: Option<bool> = None;
    let mut see = |down: bool| -> bool {
        let agrees = found.is_none_or(|known| known == down);
        found = Some(down);
        agrees
    };
    for c in re!(
        r"(?i)\b(ascending|increasing|rising|upwards?|descending|decreasing|falling|downwards?)\b"
    )
    .captures_iter(text)
    {
        let word = c.get(1)?.as_str().to_ascii_lowercase();
        let down = [
            "descending",
            "decreasing",
            "falling",
            "downward",
            "downwards",
        ]
        .contains(&word.as_str());
        if !see(down) {
            return None;
        }
    }
    // "From small to large", in either direction.
    for c in re!(r"(?i)\b(?:(small|low|short|few|light|young)|(large|big|high|long|many|heavy|old)) to (?:(small|low|short|few|light|young)|(large|big|high|long|many|heavy|old))\b").captures_iter(text) {
        let down = match (c.get(1).is_some(), c.get(4).is_some()) {
            (true, true) => false,
            (false, false) => true,
            _ => return None,
        };
        if !see(down) {
            return None;
        }
    }
    // "Starting with the smallest".
    for c in re!(r"(?i)\b(?:starting|beginning) (?:with|from) the ([a-z]+)\b").captures_iter(text) {
        let word = c.get(1)?.as_str();
        if !(low(word)
            || re!(r"(?i)^(?:largest|highest|biggest|greatest|most|longest)$").is_match(word))
            || !see(!low(word))
        {
            return None;
        }
    }
    for c in re!(
        r"(?i)\b(smallest|lowest|low|least|fewest|shortest|largest|highest|high|biggest|greatest|most|longest)(?: [a-z]+){0,2}? (first|last|at the top|on top|at the bottom)\b"
    )
    .captures_iter(text)
    {
        let first = !matches!(
            c.get(2)?.as_str().to_ascii_lowercase().as_str(),
            "last" | "at the bottom"
        );
        if !see(low(c.get(1)?.as_str()) != first) {
            return None;
        }
    }
    for c in re!(
        r"(?i)\b(smallest|lowest|low|least|fewest|shortest|largest|highest|high|biggest|greatest|most|longest)(?: [a-z]+){0,3}?,? (?:down |up |through |and (?:down |up )?)?to (?:the )?(smallest|lowest|low|least|fewest|shortest|largest|highest|high|biggest|greatest|most|longest)\b"
    )
    .captures_iter(text)
    {
        let (from, to) = (low(c.get(1)?.as_str()), low(c.get(2)?.as_str()));
        if from == to || !see(!from) {
            return None;
        }
    }
    found
}

/// Whether a status is written like an everyday word.
fn common(value: &str) -> bool {
    [
        "yes", "no", "on", "off", "in", "out", "all", "new", "open", "done", "not", "one",
    ]
    .iter()
    .any(|w| value.eq_ignore_ascii_case(w))
}

/// Where an everyday word is named as a status: "is yes", "marked no".
fn cited(text: &str, value: &str) -> Option<usize> {
    text.match_indices(value).map(|(at, _)| at).find(|at| {
        let whole = text
            .as_bytes()
            .get(at + value.len())
            .is_none_or(|b| !b.is_ascii_alphanumeric());
        // "With the status open" needs no more to be a citation.
        let after = text
            .get(..*at)
            .is_some_and(|lead| re!(r"(?i)\bthe (?:status|state|condition) $").is_match(lead));
        whole && after
            || whole
                && text.get(..*at).is_some_and(|lead| {
                    re!(r#"(?i)(?:\b(?:is|are|says|say|reads|marked|as|equals|of|not) |= ?|: |")$"#)
                        .is_match(lead)
                })
                && !re!(r"(?i)^ (?:[a-rt-z]|s[a-gi-z])")
                    .is_match(text.get(at + value.len()..).unwrap_or(""))
    })
}

pub(super) fn read_rules<'a>(
    doc: &Doc<'a>,
    header: &[&'a str],
    body: &[Vec<&'a str>],
) -> Option<Rules<'a>> {
    let statements = doc.statements();
    // The keys of the inner objects are quoted and are column names.
    let mut keys: Vec<(&'a str, usize, bool)> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for text in &statements {
        for c in re!(
            r#"(?i)"([a-z_][a-z0-9_ -]*)"(?::? ?,? ?\(?(?:[a-z]+ ){0,3}?(?:an? |the )?(string|number|integer|text|numeric)\b\)?)?"#
        )
        .captures_iter(text)
        {
            let name: &'a str = c.get(1)?.as_str();
            let column = (0..header.len())
                .find(|i| header.get(*i).is_some_and(|h| h.eq_ignore_ascii_case(name)))?;
            let kind = c.get(2)?.as_str().to_ascii_lowercase();
            if keys.iter().any(|(_, known, _)| *known == column) {
                return None;
            }
            keys.push((name, column, !matches!(kind.as_str(), "string" | "text")));
        }
    }
    if keys.is_empty() || keys.len() > 6 {
        return None;
    }
    let is_key = |at: usize| keys.iter().any(|(_, k, _)| *k == at);
    // The status: the one value of another column that the rules name.
    let mut said: Vec<(usize, &'a str)> = Vec::new();
    for column in (0..header.len()).filter(|at| !is_key(*at)) {
        for value in body.iter().filter_map(|row| row.get(column).copied()) {
            let wordy = (value.len() >= 2 || statements.iter().any(|s| cited(s, value).is_some()))
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphabetic() || b" -_".contains(&b));
            if wordy
                && !said.contains(&(column, value))
                && statements.iter().any(|s| holds_phrase(s, value))
            {
                said.push((column, value));
            }
        }
    }
    // "No" and the like are words of their own unless named as a value.
    said.retain(|(_, value)| {
        !common(value) || statements.iter().any(|s| cited(s, value).is_some())
    });
    let filter_at = match said.as_slice() {
        [] => None,
        [(column, _)] => Some(*column),
        _ => return None,
    };
    // Grouping is by the one column left over, which the rules must name.
    let free: Vec<usize> = (0..header.len())
        .filter(|at| !is_key(*at) && Some(*at) != filter_at)
        .collect();
    let [group] = free.as_slice() else {
        return None;
    };
    let group_name = *header.get(*group)?;
    if !statements.iter().any(|s| named(s, group_name)) {
        return None;
    }
    for row in body {
        for (i, cell) in row.iter().enumerate() {
            let listed = i == *group || keys.iter().any(|(_, k, number)| *k == i && !*number);
            let lower = cell.to_ascii_lowercase();
            if listed && !lower.contains(' ') && !names.contains(&lower) {
                names.push(lower);
            }
        }
    }
    let mut page = Page::new(&statements, names, RISK);
    page.knows(doc.rows.first().copied());
    page.knows(SUBJECT.iter().copied());
    page.all(re!(
        r#"(?i)"[a-z_][a-z0-9_ -]*"(?::? ?,? ?\(?(?:[a-z]+ ){0,3}?(?:an? |the )?(?:string|number|integer|text|numeric)\b\)?)?"#
    ));
    page.all(re!(r"[{}\[\]]|\.\.\."));
    // The stated number of keys must be the number given.
    for hit in page.all(re!(concat!(r"(?i)\b", num!(), r" keys\b"))) {
        if hit.get(1).and_then(count) != i64::try_from(keys.len()).ok() {
            return None;
        }
    }
    // "Use the zones as keys".
    for hit in page.find(re!(r"(?i)^use the ([a-z_]+) as (?:the )?keys$")) {
        if hit.get(1).is_some_and(|word| named(word, group_name)) {
            page.mark(hit.at, hit.start(), hit.end());
        }
    }
    // "Group by zone" names the column the rows are cut by.
    for hit in page.find(re!(r"(?i)\b(?:group(?:ed)?|nest(?:ed)?|organi[sz]ed) (?:(?:the )?(?:remaining )?(?:rows|records|table) |it |them |everything )?(?:by|under) (?:the |each )?([a-z_]+)\b")) {
        if hit.get(1).is_some_and(|word| named(word, group_name)) {
            page.mark(hit.at, hit.start(), hit.end());
        }
    }
    // A group left with nothing: said to be dropped, or not said.
    let mut drop_empty = false;
    for at in 0..page.len() {
        let text = page.text(at);
        let clauses: Vec<(usize, usize)> = re!(r"[^,;]+")
            .find_iter(text)
            .map(|m| (m.start(), m.end()))
            .collect();
        for (i, (from, to)) in clauses.iter().copied().enumerate() {
            let part = text.get(from..to)?;
            let empty = re!(
                r"(?i)\b(?:nobody|no one|no-one|empty|none|nothing|without any|no (?:[a-z]+ ){0,2}[a-z]+)\b"
            )
            .is_match(part);
            if !empty || !named(part, group_name) {
                continue;
            }
            let leading = re!(r"(?i)^\s*(?:and |but )?no ").is_match(part)
                && re!(r"(?i)\bempty\b").is_match(part);
            let verbs_in = |page: &Page, lo: usize, hi: usize| -> Vec<(usize, usize)> {
                re!(dropping!())
                    .find_iter(text.get(lo..hi).unwrap_or(""))
                    .map(|m| (lo + m.start(), lo + m.end()))
                    .filter(|(a, b)| page.is_unread(at, *a, *b))
                    .collect()
            };
            let mut span = (from, to);
            let mut verbs = verbs_in(&page, from, to);
            // "... are dropped, and so is any group with nothing left".
            let echoed = re!(r"(?i)\bso (?:is|are|do|does|should|must)\b").is_match(part);
            if echoed && i > 0 {
                let before = clauses.get(i - 1)?;
                if re!(dropping!()).is_match(text.get(before.0..before.1)?) {
                    drop_empty = true;
                    page.mark(at, from, to);
                    continue;
                }
            }
            // "If a group has nobody, leave it out": the verb comes after.
            if verbs.is_empty() && !leading {
                let Some((next_from, next_to)) = clauses.get(i + 1).copied() else {
                    continue;
                };
                let next = text.get(next_from..next_to)?;
                let about = named(next, group_name)
                    || re!(r"(?i)\b(?:it|them|that one|those)\b").is_match(next);
                let status = said
                    .first()
                    .is_some_and(|(_, value)| holds_phrase(next, value));
                verbs = verbs_in(&page, next_from, next_to);
                if verbs.is_empty() || !about || status {
                    continue;
                }
                span = (from, next_to);
            }
            let whole = text.get(span.0..span.1)?;
            if re!(r"(?i)\b(?:still|keep|retain|stays?|remains? in)\b").is_match(whole) {
                return None;
            }
            drop_empty = true;
            for (a, b) in verbs {
                page.mark(at, a, b);
            }
            // The words of these clauses alone are vouched for.
            let rest: Vec<(usize, usize)> = re!(r"[A-Za-z']+")
                .find_iter(whole)
                .filter(|m| EMPTY_NOISE.contains(&m.as_str().to_ascii_lowercase().as_str()))
                .map(|m| (span.0 + m.start(), span.0 + m.end()))
                .collect();
            for (a, b) in rest {
                page.mark(at, a, b);
            }
            // "No paid holders": the status said again inside the clause.
            if let Some((_, value)) = said.first() {
                for (j, _) in part.match_indices(value) {
                    page.mark(at, from + j, from + j + value.len());
                }
            }
        }
    }
    // Whether the rows with the status are the ones kept.
    let mut filter = None;
    if let Some((column, value)) = said.first().copied() {
        let mut keep: Option<bool> = None;
        for at in 0..page.len() {
            let text = page.text(at);
            let spots: Vec<usize> = text
                .match_indices(value)
                .map(|(i, _)| i)
                .filter(|i| page.is_unread(at, *i, *i + value.len()))
                .filter(|i| !common(value) || cited(text, value) == Some(*i))
                .filter(|i| {
                    let edge = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
                    edge(i.checked_sub(1).and_then(|j| text.as_bytes().get(j)))
                        && edge(text.as_bytes().get(*i + value.len()))
                })
                .collect();
            for pos in spots {
                let lo = text.get(..pos)?.rfind([',', ';']).map_or(0, |i| i + 1);
                let lo = text.get(..pos)?.rfind(" - ").map_or(lo, |i| lo.max(i + 3));
                let hi = text
                    .get(pos..)?
                    .find([',', ';'])
                    .map_or(text.len(), |i| pos + i);
                let hi = text.get(pos..)?.find(" - ").map_or(hi, |i| hi.min(pos + i));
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
                    "not marked ",
                    "not shown as ",
                    "not ",
                ]
                .iter()
                .find(|d| head.ends_with(**d));
                page.mark(at, pos - denial.map_or(0, |d| d.len()), pos + value.len());
                let clause = text.get(lo..hi)?;
                let drops = re!(dropping!())
                    .find_iter(clause)
                    .filter(|m| page.is_unread(at, lo + m.start(), lo + m.end()))
                    .count();
                let only = re!(r"(?i)\b(?:only|keep|retain|include|export|select|want|need)\b")
                    .is_match(clause);
                let dropping = match (drops, only) {
                    (1, false) => true,
                    (0, true) => false,
                    _ => return None,
                };
                for m in re!(dropping!()).find_iter(clause) {
                    page.mark(at, lo + m.start(), lo + m.end());
                }
                let kept = dropping == denial.is_some();
                if keep.is_some_and(|known| known != kept) {
                    return None;
                }
                keep = Some(kept);
                page.excuse(at, FILTER_NOISE);
            }
        }
        // "Keep those marked so; discard the rest."
        if keep == Some(true) {
            for hit in page.all(re!(
                r"(?i)\b(?:discard|drop|ignore|skip|omit|exclude|remove|leave out) (?:the rest|the others|all others|everything else|all the rest)\b"
            )) {
                page.excuse(hit.at, FILTER_NOISE);
            }
        }
        filter = Some((column, value, keep?));
    }
    // The order inside a group: a direction and one key column.
    let mut sort = None;
    let ordering = re!(
        r"(?i)\b(?:sort(?:ed|s)?|order(?:ed|s)?|arrang(?:e|ed|es)|rank(?:ed)?|ascending|descending|increasing|decreasing|(?:smallest|lowest|fewest|least|most|largest|highest|biggest|greatest|low|high|small|large|oldest|youngest|longest|shortest)\b[^.;]{0,40}\b(?:first|last|to)|alphabetical(?:ly)?|a ?(?:-|to|through) ?z)\b"
    );
    for at in page.places(ordering) {
        let text = page.text(at);
        // Of ages, the oldest is the highest.
        let aged = header.iter().any(|h| h.eq_ignore_ascii_case("age"));
        let spoken = if aged {
            re!(r"(?i)\boldest\b")
                .replace_all(text, "highest")
                .replace("youngest", "lowest")
        } else if header.iter().any(|h| h.eq_ignore_ascii_case("length")) {
            re!(r"(?i)\b(longest|shortest)\b")
                .replace_all(text, "$1 length")
                .to_string()
        } else {
            text.to_string()
        };
        let alphabet =
            re!(r"(?i)\b(?:alphabetical(?:ly)?|a ?(?:-|to|through) ?z)\b").is_match(text);
        let down = if alphabet {
            // Backwards through the alphabet is rare enough to leave.
            if re!(r"(?i)\b(?:reverse|z ?(?:-|to) ?a|descending|last|not)\b").is_match(text) {
                return None;
            }
            false
        } else if let Some(down) = direction(&spoken) {
            down
        } else {
            continue;
        };
        let mut columns: Vec<usize> = keys
            .iter()
            .filter(|(_, k, _)| header.get(*k).is_some_and(|name| named(&spoken, name)))
            .map(|(_, k, _)| *k)
            .collect();
        if columns.len() > 1 {
            // Of several keys named, the one right after "by" or "of".
            columns.retain(|k| {
                header.get(*k).is_some_and(|name| {
                    let name = name.to_ascii_lowercase();
                    let lower = text.to_ascii_lowercase();
                    [
                        "by ",
                        "by the ",
                        "of ",
                        "of the ",
                        "on ",
                        "on the ",
                        "by their ",
                        "by its ",
                    ]
                    .iter()
                    .any(|lead| lower.contains(&format!("{lead}{name}")))
                })
            });
        }
        if columns.is_empty() {
            columns = keys
                .iter()
                .filter(|(_, _, number)| *number != alphabet)
                .map(|(_, k, _)| *k)
                .collect();
        }
        let [column] = columns.as_slice() else {
            return None;
        };
        if !keys
            .iter()
            .any(|(_, k, number)| k == column && *number != alphabet)
            || sort.is_some()
        {
            return None;
        }
        sort = Some((*column, down));
        page.all_in(at, re!(
            r"(?i)\b(?:ascending|increasing|rising|upwards?|descending|decreasing|falling|downwards?|smallest|lowest|low|least|fewest|shortest|largest|highest|high|biggest|greatest|most|longest|first|last|sorted|ordered|order|sort|small|large|down to|up to|alphabetical(?:ly)?|(?:from )?a ?(?:-|to|through) ?z)\b"
        ));
        if aged {
            page.all_in(at, re!(r"(?i)\b(?:oldest|youngest)\b"));
        }
        page.excuse(at, SHAPE_NOISE);
    }
    // An order spoken of but not followed is not the order of the rows.
    let ordered = re!(
        r"(?i)\b(?:sort\w*|order(?:ed|s)?|arrang\w*|rank\w*|sequence|ascending|descending|small\w*|big\w*|larg\w*|low\w*|high\w*|(?:old|young|new|earli|late)(?:er|est)|alphabet\w*|chronolog\w*)\b"
    );
    if sort.is_none() && !page.places(ordered).is_empty() {
        return None;
    }
    // The sentences that describe the shape may count and nest.
    let shape = re!(r"(?i)\b(?:objects?|arrays?|keys?|keyed|JSON|values?|entry|entries)\b");
    for at in page.places(shape) {
        // The shape is told by what holds what, not by the bare words.
        if re!(r#"(?i)"|\b(?:each|every|per|keys?|keyed|JSON|single|one|contains?|inner|outer|outermost|inside|within|top[- ]level|members|elements|under|array of objects)\b"#).is_match(page.text(at)) {
            page.all_in(at, re!(r"(?i)\b(?:objects?|arrays?)\b"));
        }
        page.excuse(at, SHAPE_NOISE);
        page.excuse(at, REPLY_NOISE);
    }
    goal_talk(
        &mut page,
        re!(r"(?i)\b(?:convert|turn|nest|restructure|export|rewrite)\b|\bas JSON\b"),
    );
    page.excuse_phrases(re!(
        r"(?i)^the keys (?:are|be|of the object (?:are|be)) the [a-z]+(?: names)?$|^(?:the )?keys$|\bpaste back\b|\bone big object\b|\bsubject to the following requirements\b"
    ));
    page.excuse_phrases(re!(r"(?i)^(?:the )?keys(?::| are| be) the [a-z]+$"));
    page.excuse_phrases(re!(r"(?i)\bno rows left\b"));
    idioms(&mut page);
    echo_header(&mut page, doc);
    layout_talk(&mut page);
    for at in 0..page.len() {
        page.excuse(at, TURNS);
    }
    (json_reply(&mut page, Shape::Nested) && page.rest_is_idle()).then_some(Rules {
        group: *group,
        keys,
        sort,
        filter,
        drop_empty,
    })
}
