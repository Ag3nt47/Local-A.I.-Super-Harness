//! Arrangements in a row read loosely: the kinds are the counted entries
//! that add up to the stated total, and each rule is a clause that names
//! one kind and says, in whatever words, that it stays together or apart.
use super::rows::{arrangements, Rule};
use super::scan::Scan;
use super::text::Reply;

/// Words that put things next to each other.
#[rustfmt::skip]
const NEAR: &[&str] = &[
    "together", "adjacent", "consecutive", "contiguous", "neighbours", "neighbors",
    "neighbouring", "neighboring", "touching", "block", "group", "clump", "cluster", "bunch",
    "run", "unit", "unbroken", "beside", "alongside", "uninterrupted", "stretch", "continuous",
    "succession", "successive", "successively", "consecutively", "touch",
];
const FAR: &[&str] = &["apart", "separated", "separate", "split"];

fn one(word: &str) -> &str {
    word.strip_suffix("es")
        .filter(|stem| stem.ends_with(['s', 'x', 'h']))
        .or(word.strip_suffix('s'))
        .unwrap_or(word)
}

/// Whether a word in a rule names a kind: the same word, its singular or
/// plural, or a longer word on the same stem ("music", "musical").
fn names(kind: &str, word: &str) -> bool {
    if one(kind) == one(word) {
        return true;
    }
    let shared = kind
        .bytes()
        .zip(word.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    shared >= 5 && kind.len().abs_diff(word.len()) <= 3 && shared + 3 >= kind.len().min(word.len())
}

/// Words that may stand in a rule without changing it.
#[rustfmt::skip]
const KNOWN: &[&str] = &[
    "stay", "remain", "stands", "hang", "hangs", "hanging", "sit", "sits", "side", "by", "form",
    "forms", "put", "placed", "standing", "position", "positions", "slots", "spots", "shoulder",
    "back", "gap", "gaps", "break", "interruption", "interruptions", "straight", "keep", "kept",
    "directly", "immediately", "coming", "row", "line", "order", "always", "allowed", "permitted",
    "at", "least", "one", "another", "doesn", "arranged", "neighbour", "neighbor", "left",
    "separated", "displayed", "seated", "planted", "neighbouring", "neighboring", "lineup",
];

/// Whether a clause ties its things to one place in the row, or to a thing
/// that is none of the kinds.
fn placed(scan: &Scan, clause: std::ops::Range<usize>, spots: &[usize]) -> bool {
    #[rustfmt::skip]
    const PLACES: &[&str] = &[
        "left", "right", "far", "first", "last", "start", "beginning", "end", "ends", "middle",
        "centre", "center", "front", "rear", "nearest", "closest", "head", "tail", "edge",
        "leftmost", "rightmost", "second", "third", "fourth", "wall", "corner", "corners",
    ];
    let beside = |at: usize| {
        let after = if scan.seq(at, &["next", "to"]) || scan.seq(at, &["adjacent", "to"]) {
            at + 2
        } else if scan.is(
            at,
            &["beside", "alongside", "touching", "touch", "by", "near"],
        ) {
            at + 1
        } else {
            return false;
        };
        let thing = after + usize::from(scan.is(after, &["the", "a", "an", "my", "our"]));
        thing > after && !spots.contains(&thing) && !spots.contains(&(thing + 1))
    };
    clause.into_iter().any(|at| {
        // "End up", "from left to right", "side by side" are no places.
        let idiom = scan.seq(at, &["end", "up"])
            || scan.seq(at, &["left", "to", "right"])
            || (at > 1 && scan.seq(at - 2, &["left", "to", "right"]));
        let free = scan.toks.get(at).is_some_and(|tok| !tok.used);
        (free && !idiom && scan.is(at, PLACES)) || beside(at)
    })
}

pub(super) fn solve(scan: &Scan) -> Option<String> {
    #[rustfmt::skip]
    const ALLOWED: &[&str] = &[
        "how", "many", "what", "which", "different", "distinct", "all", "each", "other",
        "another", "must", "should", "single", "there", "rows", "row", "lines", "line", "orders",
        "can", "could", "may", "need", "needs", "if", "when", "such", "total", "number", "count",
        "these", "following", "rules", "rule", "conditions", "condition", "both", "any", "always",
        "whole", "next", "required", "given",
        "arrangement", "arrangements", "arrange", "arranged", "arranging", "ordering",
        "orderings", "ups", "lineup", "lineups", "layout", "layouts", "display", "displays",
        "displayed", "sequence", "sequences", "permutation", "permutations", "put", "lay",
        "laid", "stand", "standing", "hang", "hanging", "hung", "sit", "seated", "keep",
        "kept", "admissible", "allowed", "valid", "permitted", "open", "look", "like", "things",
        "items", "position", "positions", "slot", "slots", "leave",
    ];
    if !matches!(scan.reply, None | Some(Reply::Number)) {
        return None;
    }
    let asks = scan.find(&["how", "many"]).is_some()
        || scan.has(&["count"])
        || scan.find(&["number", "of"]).is_some();
    #[rustfmt::skip]
    let lined = scan.has(&[
        "row", "line", "lined", "lines", "queue", "shelf", "rack", "straight", "along", "orders",
        "order",
    ])
        || scan.find(&["left", "to", "right"]).is_some()
        || scan.find(&["side", "by", "side"]).is_some();
    if !asks || !lined {
        return None;
    }
    // What is counted has to be the arrangements, not the things.
    #[rustfmt::skip]
    const COUNTED: &[&str] = &[
        "way", "ways", "order", "orders", "ordering", "orderings", "arrangement", "arrangements",
        "row", "rows", "line", "lines", "ups", "lineup", "lineups", "layout", "layouts", "display",
        "displays", "sequence", "sequences", "permutation", "permutations",
    ];
    let other = (0..scan.toks.len()).any(|at| {
        let many = scan.seq(at, &["how", "many"])
            || (scan.seq(at, &["number", "of"]) && scan.asking(scan.sent(at)));
        many && !(at + 2..at + 7).any(|i| scan.sent(i) == scan.sent(at) && scan.is(i, COUNTED))
    });
    if other {
        return None;
    }
    let scan = &mut scan.clone();
    scan.take_words(&["row", "line", "lined", "queue", "shelf", "rack", "straight"]);
    // The total: a number of things called different.
    let differ = ["different", "distinct", "distinguishable"];
    // "No two alike" says so of all the things counted first.
    let unlike = (0..scan.toks.len()).find(|at| {
        scan.seq(*at, &["no", "two"])
            && (scan.is(at + 2, &["alike", "identical"])
                || scan.seq(at + 2, &["the", "same"])
                || (scan.is(at + 2, &["are", "of"]) && scan.is(at + 3, &["alike", "identical"])))
    });
    if let Some(at) = unlike {
        scan.take_all(at..at + 4);
    }
    let total_at = (0..scan.toks.len()).find(|at| {
        scan.num(*at).is_some()
            && ((unlike.is_some() && scan.num(*at) > Some(3))
                || (at + 1..at + 6)
                    .take_while(|i| {
                        scan.sent(*i) == scan.sent(*at)
                            && (scan.num(*i).is_none() || scan.low(*i) == "one")
                    })
                    .any(|i| scan.is(i, &differ)))
    })?;
    let total = usize::try_from(scan.num(total_at)?).ok()?;
    scan.take(total_at);
    // The kinds: the first run of numbers that adds up to the total.
    // "In one row" counts no kind.
    let layout = [
        "row", "line", "queue", "shelf", "rack", "file", "single", "straight", "long",
    ];
    let numbers: Vec<usize> =
        // "Each one", "one of them": no count either.
        (0..scan.toks.len())
            .filter(|at| {
                let each = scan.low(*at) == "one" && *at > 0 && scan.is(at - 1, &["each", "every"]);
                // "Along one washing line".
                let place = scan.low(*at) == "one"
                    && *at > 0
                    && scan.is(at - 1, &["along", "in", "on", "into", "onto", "as", "of", "at", "only", "from"]);
                scan.num(*at).is_some() && !scan.is(at + 1, &layout) && !scan.is(at + 1, NEAR) && !each && !place
            })
            .collect();
    let mut entries = None;
    'search: for start in 0..numbers.len() {
        let mut sum = 0u64;
        for end in start..numbers.len() {
            sum = sum.checked_add(scan.num(*numbers.get(end)?)?)?;
            if sum == u64::try_from(total).ok()? && end > start {
                entries = Some(numbers.get(start..=end)?.to_vec());
                break 'search;
            }
            if sum >= u64::try_from(total).ok()? {
                break;
            }
        }
    }
    let entries = entries?;
    if !(2..=6).contains(&entries.len()) || total > 14 {
        return None;
    }
    // The kinds are listed together: in one sentence, or one to a line.
    let listed = entries.windows(2).all(|pair| match pair {
        [a, b] => scan.sent(*a) == scan.sent(*b) && b - a <= 8,
        _ => false,
    });
    let rows = entries.windows(2).all(|pair| match pair {
        [a, b] => scan.sent(*a).checked_add(1) == Some(scan.sent(*b)),
        _ => false,
    });
    if !listed && !rows {
        return None;
    }
    // Each entry's words: what follows the number, or what stands before
    // it in a labelled list.
    #[rustfmt::skip]
    const SMALL: &[&str] = &[
        "are", "is", "of", "them", "these", "about", "from", "which", "the", "ones", "one",
        "were", "made", "in", "with", "that", "a", "an", "different", "distinct",
    ];
    let mut words: Vec<Vec<usize>> = Vec::new();
    for (k, at) in entries.iter().enumerate() {
        let stop = entries.get(k + 1).copied().unwrap_or(usize::MAX);
        let mut own = Vec::new();
        let mut next = at + 1;
        while next < stop && next < at + 6 && scan.sent(next) == scan.sent(*at) {
            let tok = scan.toks.get(next)?;
            if tok.mark || tok.low == "and" || tok.num.is_some() {
                break;
            }
            if !SMALL.contains(&tok.low.as_str()) {
                own.push(next);
            }
            next += 1;
        }
        if own.is_empty() {
            let mut before = at.checked_sub(1)?;
            while scan.low(before) == ":" {
                before = before.checked_sub(1)?;
            }
            while own.len() < 3 && scan.sent(before) == scan.sent(*at) {
                let tok = scan.toks.get(before)?;
                if tok.mark || tok.used || tok.num.is_some() || tok.low == "and" {
                    break;
                }
                if !SMALL.contains(&tok.low.as_str()) {
                    own.push(before);
                }
                let Some(earlier) = before.checked_sub(1) else {
                    break;
                };
                before = earlier;
            }
        }
        // A kind may be called by a loaded word ("round tiles"), but not
        // by one that says the things are alike.
        let alike = [
            "identical",
            "indistinguishable",
            "alike",
            "same",
            "equal",
            "duplicate",
            "copies",
        ];
        let denied = own.iter().any(|i| !scan.denials(*i..*i + 1).is_empty());
        if own.is_empty() || denied || own.iter().any(|i| scan.is(*i, &alike)) {
            return None;
        }
        words.push(own);
    }
    // A word every entry carries is the name of the things, not of a kind.
    let mut kinds: Vec<(Vec<String>, usize)> = Vec::new();
    for (own, at) in words.iter().zip(&entries) {
        let shared = |word: &str| {
            words
                .iter()
                .all(|other| other.iter().any(|i| scan.low(*i) == word))
        };
        let name: Vec<String> = own
            .iter()
            .map(|i| scan.low(*i).to_string())
            .filter(|word| !shared(word))
            .collect();
        if name.is_empty() {
            return None;
        }
        kinds.push((name, usize::try_from(scan.num(*at)?).ok()?));
    }
    // What every entry is called: "three club banners, two flag banners".
    let common: Vec<String> = words.first().map_or(Vec::new(), |own| {
        let every = |word: &str| {
            words
                .iter()
                .all(|other| other.iter().any(|i| scan.low(*i) == word))
        };
        let said = own.iter().map(|i| scan.low(*i).to_string());
        said.filter(|word| every(word)).collect()
    });
    for at in 0..scan.toks.len() {
        if common.iter().any(|word| word == scan.low(at)) {
            scan.take(at);
        }
    }
    for (own, at) in words.iter().zip(&entries) {
        scan.take(*at);
        for word in own {
            scan.take(*word);
        }
    }
    // "The eight plants": the total said again.
    for at in 0..scan.toks.len() {
        if scan.num(at).and_then(|n| usize::try_from(n).ok()) == Some(total) {
            scan.take(at);
        }
    }
    let kind_of = |word: &str| {
        let mut hits = (0..kinds.len()).filter(|k| {
            kinds
                .get(*k)
                .is_some_and(|(name, _)| name.iter().any(|n| names(n, word)))
        });
        let kind = hits.next()?;
        hits.next().is_none().then_some(kind)
    };
    // Clause by clause: one kind, and whether it stays together or apart.
    let mut rules: Vec<Rule> = Vec::new();
    let mut earlier: Option<bool> = None;
    // A kind named in one clause and meant by "they" in the next.
    let mut meant: Option<(usize, usize)> = None;
    let mut start = 0;
    while start < scan.toks.len() {
        if scan.toks.get(start).is_some_and(|tok| tok.mark) {
            start += 1;
            continue;
        }
        let end = scan.fore(start);
        let free = |at: usize| scan.toks.get(at).is_some_and(|tok| !tok.used);
        let mut named: Vec<usize> = Vec::new();
        let mut spots = Vec::new();
        for at in start..end {
            if let Some(kind) = kind_of(scan.low(at)).filter(|_| free(at)) {
                if !named.contains(&kind) {
                    named.push(kind);
                }
                spots.push(at);
            }
        }
        let near: Vec<usize> = (start..end)
            .filter(|at| {
                // A kind may itself be called "neighbours".
                (free(*at) && scan.is(*at, NEAR))
                    || scan.seq(*at, &["next", "to"])
                    || scan.seq(*at, &["side", "by", "side"])
                    || scan.seq(*at, &["shoulder", "to", "shoulder"])
                    || scan.seq(*at, &["back", "to", "back"])
                    || (scan.is(*at, &["follow", "after", "behind"])
                        && (scan.seq(at + 1, &["one", "another"])
                            || scan.seq(at + 1, &["each", "other"]))
                        && (at + 3 >= end
                            || scan.toks.get(at + 3).is_some_and(|tok| tok.mark)
                            || scan.low(at + 3) == "without"))
            })
            .collect();
        let far: Vec<usize> = (start..end).filter(|at| scan.is(*at, FAR)).collect();
        // "Nothing between them", "no gap": a denial that says together.
        let gap = (start..end).find(|at| {
            scan.is(
                *at,
                &[
                    "between",
                    "gap",
                    "gaps",
                    "break",
                    "interruption",
                    "interruptions",
                ],
            )
        });
        let mut denied = scan.denials(start..end);
        denied.extend((start..end).filter(|at| {
            scan.is(
                *at,
                &[
                    "refuses",
                    "refuse",
                    "forbids",
                    "avoid",
                    "avoids",
                    "hate",
                    "hates",
                    "dislike",
                    "dislikes",
                    "forbidden",
                    "prohibited",
                    "banned",
                    "disallowed",
                ],
            )
        }));
        let pairwise =
            (start..end).find(|at| scan.is(*at, &["no", "any"]) && scan.low(at + 1) == "two");
        // A kind named by its size alone: "the four Spanish postcards".
        if named.is_empty() && !(near.is_empty() && far.is_empty()) {
            for at in start..end {
                let Some(size) = scan.num(at).and_then(|n| usize::try_from(n).ok()) else {
                    continue;
                };
                let mut sized =
                    (0..kinds.len()).filter(|k| kinds.get(*k).is_some_and(|kind| kind.1 == size));
                let lead = at > 0
                    && scan.is(
                        at - 1,
                        &["the", "all", "both", "these", "those", "her", "his", "my"],
                    );
                if let (Some(kind), None, true) = (sized.next(), sized.next(), lead) {
                    named.push(kind);
                    spots.push(at);
                    break;
                }
            }
        }
        let cued = !(near.is_empty() && far.is_empty() && gap.is_none());
        let they = (start..end).any(|at| scan.is(at, &["they", "them", "these", "those"]));
        if let (Some((kind, sent)), true, true) =
            (meant, named.is_empty() && cued && they, gap.is_none())
        {
            if sent == scan.sent(start) {
                named.push(kind);
                meant = None;
            }
        }
        // "The two Danes had a quarrel, so ...": nothing is said yet.
        let so = (start..end).any(|at| scan.is(at, &["so", "must", "should", "may"]));
        if let ([kind], false, true, None) =
            (named.as_slice(), cued || so, denied.is_empty(), meant)
        {
            meant = Some((*kind, scan.sent(start)));
            for spot in &spots {
                let size = scan.num(spot.saturating_sub(1)).map(usize::try_from);
                if size.is_some_and(|size| size == Ok(kinds.get(*kind).map_or(0, |kind| kind.1))) {
                    scan.take(spot - 1);
                }
                scan.take(*spot);
            }
            start = end;
            continue;
        }
        // "If the novels stand together, the atlases do not": a condition.
        let when = (start..end).any(|at| scan.is(at, &["if", "when", "unless", "whenever", "or"]));
        if when && cued && !scan.asking(scan.sent(start)) {
            return None;
        }
        match named.as_slice() {
            [] => {
                // "..., one next to the other" says a block again.
                // And "no other book coming between them".
                let shut = if gap.is_some() {
                    denied.len() == 1
                } else {
                    denied.is_empty()
                };
                let again = cued && earlier == Some(true) && shut && far.is_empty();
                // "Laid side by side in a row" is said of the whole row.
                let row = near.iter().all(|at| scan.low(*at) == "side")
                    && far.is_empty()
                    && denied.is_empty();
                if again {
                    scan.take_all(start..end);
                } else if cued && !row {
                    return None;
                }
            }
            [kind] => {
                let size = kinds.get(*kind)?.1;
                // "Together beside the door", "together at the far left": a
                // place in the row, or a neighbour that is no kind.
                // Any other word there may turn the rule round: "a crime to
                // have them together", "too large to stand together".
                let turned = (start..end).any(|at| {
                    let name = scan
                        .toks
                        .get(at)
                        .is_some_and(|tok| tok.raw.starts_with(|c: char| c.is_ascii_uppercase()));
                    let cue = near.contains(&at)
                        || far.contains(&at)
                        || denied.contains(&at)
                        || spots.contains(&at);
                    scan.low(at) == "too"
                        || scan.seq(at, &["used", "to"])
                        || (!cue && !name && scan.thing(at, KNOWN) && scan.thing(at, ALLOWED))
                });
                if turned || placed(scan, start..end, &spots) {
                    return None;
                }
                // The size said with the name has to be the kind's.
                for spot in &spots {
                    for at in start.max(spot.saturating_sub(2))..*spot {
                        if let Some(count) =
                            scan.num(at).filter(|_| Some(at) != pairwise.map(|p| p + 1))
                        {
                            if usize::try_from(count) != Ok(size) {
                                return None;
                            }
                            scan.take(at);
                        }
                    }
                    scan.take(*spot);
                }
                let mut denials = denied.len();
                if gap.is_some() {
                    // The denial belongs to the gap.
                    denials = denials.checked_sub(1)?;
                }
                let so = (start..end).any(|at| {
                    scan.seq(at, &["so", "are"])
                        || scan.seq(at, &["so", "do"])
                        || scan.seq(at, &["so", "must"])
                });
                // "May be adjacent" allows; it does not require.
                let allows = (start..end)
                    .any(|at| scan.is(at, &["may", "might", "can", "could", "allowed", "free"]));
                if allows && denials == 0 {
                    return None;
                }
                let together = match (near.is_empty() && gap.is_none(), far.is_empty(), denials) {
                    (false, true, 0) => true,
                    (false, true, 1) | (true, false, 0) => false,
                    (true, true, 0) if so => earlier?,
                    _ => return None,
                };
                if size < 2 {
                    return None;
                }
                if together {
                    rules.push(Rule::Block(*kind));
                } else {
                    // For three or more, "not together" could mean no two
                    // touch or just not all in one run.
                    let clear = size == 2 || pairwise.is_some() || !far.is_empty();
                    if !clear {
                        return None;
                    }
                    rules.push(Rule::Apart(*kind, *kind));
                }
                earlier = Some(together);
                for at in start..end {
                    // "Separated by at least one other flag" is what apart
                    // means.
                    if scan.seq(at, &["by", "at", "least", "one"]) && !far.is_empty() {
                        scan.take_all(at..at + 4);
                    }
                    let cue = near.contains(&at)
                        || far.contains(&at)
                        || denied.contains(&at)
                        || Some(at) == gap;
                    let pair = pairwise.is_some_and(|p| at == p || at == p + 1);
                    if cue
                        || pair
                        || scan.is(at, &["to", "by", "side", "shoulder", "so", "back", "one"])
                    {
                        scan.take(at);
                    }
                }
            }
            _ => return None,
        }
        start = end;
    }
    for at in 0..scan.toks.len() {
        if scan.seq(at, &["the", "order", "of"]) {
            scan.take(at + 1);
        }
        if scan.seq(at, &["left", "to", "right"]) {
            scan.take_all(at..at + 3);
        }
        if scan.seq(at, &["end", "up"]) || scan.seq(at, &["ends", "up"]) {
            scan.take(at);
        }
    }
    // "How many satisfy both wishes" with one wish read.
    let both = scan.toks.iter().any(|tok| !tok.used && tok.low == "both");
    if (both && rules.len() != 2) || rules.is_empty() || meant.is_some() || !scan.idle(ALLOWED) {
        return None;
    }
    let sizes: Vec<usize> = kinds.iter().map(|(_, size)| *size).collect();
    arrangements(&sizes, &rules)
}
