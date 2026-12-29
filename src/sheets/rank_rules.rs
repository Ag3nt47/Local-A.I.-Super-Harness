//! The limits of a ranking and the order its columns are compared in.

use super::{Cmp, Grid, Prose, Sent};

/// Where a sentence names a column: by its whole header, or by a word only
/// that header has.
pub(super) fn mentions(s: &Sent, grid: &Grid, col: usize) -> Vec<(usize, usize)> {
    let Some(head) = grid.head.get(col) else {
        return Vec::new();
    };
    let mut out = s.phrase(head);
    for word in head.split(' ').filter(|w| w.len() >= 4) {
        let shared = grid
            .head
            .iter()
            .enumerate()
            .any(|(c, h)| c != col && h.split(' ').any(|w| super::same(w, word)));
        let plain = [
            "score", "number", "count", "total", "rate", "first", "last", "name", "done",
        ]
        .contains(&word);
        if shared || plain {
            continue;
        }
        for (from, to) in s.phrase(word) {
            if !out.iter().any(|(a, b)| *a <= from && to <= *b) {
                out.push((from, to));
            }
        }
    }
    out.sort_unstable();
    out
}

/// A bound set out as a label: "Minimum exam: 70", "max faults = 1".
pub(super) fn labelled(s: &Sent, from: usize) -> Option<Cmp> {
    let before = s.before(from, 40);
    let c = re!(
        r"(?-u)\b(?:(minimum|min|lowest allowed|floor)|(maximum|max|highest allowed|ceiling|limit))\b[a-z ]{0,24}[:=] ?$"
    )
    .captures(before)?;
    let word = c.get(1).or(c.get(2))?;
    let base = from - before.len();
    s.mark(base + word.start(), base + word.end());
    Some(if c.get(1).is_some() { Cmp::Ge } else { Cmp::Le })
}

#[derive(Clone, Copy)]
pub(super) struct Limit {
    pub(super) col: usize,
    pub(super) cmp: Cmp,
    pub(super) value: i128,
    pub(super) sent: usize,
    pub(super) at: usize,
}

/// Whether a text speaks of who goes or of who stays, by its own words.
pub(super) fn worded(text: &str) -> Option<bool> {
    // "Came out at 80" throws nobody out.
    let text = &*re!(r"(?-u)\b(?:com\w+|came|work\w*|turn\w*) out\b").replace_all(text, "was");
    // "No person shall be chosen whose...", "I don't want anyone with...".
    let bounding = re!(r"(?-u)^ ?no (?:more|fewer|less|lower|higher|greater)\b").is_match(text);
    let refused = !bounding && re!(
        r"(?-u)^(?:no|none|nobody)\b[ -~]{0,40}\b(?:shall|may|can|should|will|is|are|gets?)\b|\b(?:not|never|\w+n't)\b(?: \w+){0,3} any(?:one|body)?\b|\b(?:cannot|can't|(?:may|must|shall|will|should|can)(?: not|n't)|won't|not to)\b (?:be |get )?(?:considered|chosen|picked|selected|eligible|included|used|hired|taken|listed|shortlisted|ranked|on)\b|\b(?:cannot|can't|can not|may not|must not|mustn't) (?:\w+ ){1,4}if\b"
    )
    .is_match(text);
    let goes = refused
        || re!(
            r"(?-u)\b(?:out|drop\w*|exclud\w+|remov\w+|reject\w*|eliminat\w+|disqualif\w+|discard\w*|ignor\w+|skip\w*|cut|struck|strike|cross\w* off|ineligible|barred|lose|loses|unacceptable|rul\w+ (?:\w+ ){0,2}out|ruled out|goes|go)\b"
        )
        .is_match(text);
    let stays = !refused
        && re!(
            r"(?-u)\b(?:keep\w*|kept|only|must|eligib\w+|stays?|qualif\w+|needs?|requires?|required|shortlist\w*|consider\w*|select\w*|has to|have to|should|minimum|maximum)\b"
        )
        .is_match(text);
    match (goes, stays) {
        (true, false) => Some(false),
        (false, true) => Some(true),
        _ => None,
    }
}

/// Whether a condition says who stays: by the words of its own part of the
/// sentence, of the parts before it, of the label the line hangs on, or of
/// the whole sentence.
pub(super) fn stays_at(s: &Sent, place: usize) -> Option<bool> {
    let (mut from, to) = s.clause(place);
    let mut found = worded(s.text(from, to));
    while found.is_none() && from > 0 {
        let (start, end) = s.clause(from - 1);
        found = worded(s.text(start, end));
        from = start;
    }
    found
        .or_else(|| worded(&s.lead))
        .or_else(|| worded(&s.low))
        // A bare "score >= 5" is a test to pass.
        .or_else(|| s.has(re!(r"[<>=]")).then_some(true))
}

/// True when the conditions of a sentence hang together the way they are
/// read: all needed to stay, any one enough to go.
pub(super) fn joined(s: &Sent, places: &[(usize, bool)]) -> bool {
    places.windows(2).all(|pair| {
        let (Some(&(a, stays)), Some(&(b, _))) = (pair.first(), pair.get(1)) else {
            return true;
        };
        let between: Vec<&str> = (0..s.words.len())
            .filter(|&i| {
                s.words
                    .get(i)
                    .is_some_and(|(from, to)| *from >= a && *to <= b && s.free(*from, *to))
            })
            .map(|i| s.word(i))
            .collect();
        let has = |list: &[&str]| between.iter().any(|w| list.contains(w));
        if stays {
            !has(&["or", "either"])
        } else {
            !has(&["and", "both"])
                || has(&[
                    "or", "nor", "any", "anyone", "anybody", "those", "so", "also", "people",
                    "whoever", "everyone", "likewise", "whose",
                ])
        }
    })
}

pub(super) struct Key {
    pub(super) col: usize,
    /// Larger first, when the words say which way.
    pub(super) high: Option<bool>,
    /// "better" was said of it.
    pub(super) good: bool,
}

/// Reads the sort keys from the sentences that name columns without
/// bounding them. Every word of direction must belong to a column.
pub(super) fn keys(
    prose: &Prose,
    grid: &Grid,
    cols: &[usize],
    name: usize,
    limited: &[usize],
) -> Option<(Vec<Key>, bool)> {
    let way = re!(
        r"(?-u)\b(?:(higher|highest|more|most|bigger|biggest|larger|largest|greater|greatest|descending|decreasing|falling|maximum|high|longest)|(fewer|fewest|lower|lowest|less|least|smaller|smallest|ascending|increasing|rising|minimum|low|shortest)|(better|best|stronger|strongest))\b"
    );
    let tie = re!(
        r"(?-u)\b(?:tie\w*|tying|level|equal\w*|same|drawn? level|an? draw|identical|split|separate\w*|otherwise)\b"
    );
    // Whether a sentence has an unread word of direction; "best first" is
    // only what a ranking is.
    let aims = |s: &Sent| {
        way.captures_iter(&s.low).any(|c| {
            let free = c.get(0).is_some_and(|m| s.free(m.start(), m.end()));
            free && c.get(3).is_none_or(|m| m.as_str() == "better")
        })
    };
    let mut out: Vec<Key> = Vec::new();
    let mut by_name = false;
    for s in &prose.sents {
        s.takes(re!(r"(?-u)\b(?:first,? )?(?:cross off|cross out|take out|remove|strike out) (?:everyone|everybody|anyone|anybody|all|those|the ones) (?:who|that) (?:can't|cannot|can not|don't|do not|doesn't|does not|isn't|is not|aren't|are not) (?:play|qualify|be chosen|be picked|go|enter|make it|meet (?:the|these) (?:rules|conditions)|allowed|eligible)\b"));
        s.takes(re!(r"(?-u)\b(?:the )?best (?:ones? |ranked )?first\b"));
        s.takes(re!(
            r"(?-u)\b(?:who|that|which) (?:receive|get|win|are given|are awarded) an? [a-z]+\b"
        ));
    }
    // How far down the order the last sentence was: the main key, the first
    // tie-break, a later one.
    let mut depth: Option<u8> = None;
    for (i, s) in prose.sents.iter().enumerate() {
        if limited.contains(&i) {
            continue;
        }
        let mut named: Vec<(usize, usize, usize)> = Vec::new();
        for &c in cols.iter().chain(std::iter::once(&name)) {
            named.extend(mentions(s, grid, c).into_iter().map(|(a, b)| (a, b, c)));
        }
        named.sort_unstable();
        let reply = s.has(re!(r"(?-u)\bjson\b"));
        let lettered = s.takes(re!(
            r"(?-u)\balphabetic\w*|\b(?:by|follow|use) the alphabet\b|\ba(?: to |-| through )z\b|\b(?:by|in) name order\b|\bname order\b"
        )) > 0;
        if s.has(re!(r"(?-u)\bz(?: to |-)a\b|\breverse\w*\b|\bbackwards?\b")) {
            return None;
        }
        if lettered {
            if reply && !s.has(re!(r"(?-u)\b(?:tie\w*|level|equal|same|still|resort|then|finally|split|draw|identical)\b")) {
                return None;
            }
            by_name = true;
            s.vouch();
        }
        if named.iter().all(|n| n.2 == name) {
            if lettered {
                s.takes(re!(r"(?-u)\bascending\b"));
                s.touch(&["first", "last"]);
            } else if !reply && (aims(s) || tie.is_match(&s.low)) {
                // "Split by who does better": it names no column to go by.
                return None;
            }
            continue;
        }
        // "The ones who missed out" speaks of no order, whatever the header:
        // left unread, it has to pass the closing check as talk.
        let orders = re!(
            r"(?-u)\b(?:by|on|rank\w*|sort\w*|order\w*|compar\w+|then|key|keys|prefer\w*|look at)\b"
        );
        if !aims(s) && !tie.is_match(&s.low) && !s.has(orders) {
            continue;
        }
        // The keys are taken in the order told, so that has to be their order.
        let letters =
            re!(r"(?-u)\balphabetic\w*|\balphabet\b|\ba(?: to |-| through )z\b|\bname order\b")
                .find(&s.low)
                .map(|m| m.start());
        let last = named.iter().rev().find(|n| n.2 != name).map(|n| n.0);
        if letters.is_some_and(|at| last.is_some_and(|l| l > at))
            || by_name && letters.is_none() && way.is_match(&s.low)
        {
            return None;
        }
        let front = s.text(0, named.first().map_or(0, |n| n.0));
        let tie = tie.is_match(front);
        let later = re!(
            r"(?-u)\b(?:still|again|too|also|after that|remaining|then|next|finally|lastly|even)\b"
        )
        .is_match(front);
        if tie
            && aims(s)
            && named
                .iter()
                .all(|n| n.2 == name || out.iter().any(|k| k.col == n.2))
        {
            return None;
        }
        let again = named.iter().all(|n| out.iter().any(|k| k.col == n.2));
        let here = match depth {
            Some(_) if later => 2,
            // "Look at their cards: fewer goes first" says one key in two goes.
            Some(before) if !tie && (again || !way.is_match(&s.low)) => before,
            _ => u8::from(tie),
        };
        match depth {
            None if tie => return None,
            Some(before) if here < before.min(1) || here == 1 && before == 2 => return None,
            _ => depth = Some(here),
        }
        for &(from, to, col) in &named {
            s.mark(from, to);
            if col != name && !out.iter().any(|k| k.col == col) {
                out.push(Key {
                    col,
                    high: None,
                    good: false,
                });
            }
        }
        // "ranks higher" is about the place in the list, not about a column.
        s.takes(re!(
            r"(?-u)\b(?:ranks?|ranked|comes?|goes?|placed|sits?|finish\w*|stands?) (?:higher|highest|above|ahead)\b"
        ));
        // Words of direction: (from, to, larger first?) or `None` for "better".
        let mut spans: Vec<(usize, usize, Option<bool>)> = Vec::new();
        // "high to low" says one thing with two such words.
        for c in re!(
            r"(?-u)\b(?:(high\w*|larg\w*|big\w*|most|great\w*|top)|(?:low\w*|small\w*|least|few\w*|bottom)) (?:down |up )?to (?:the )?(?:high\w*|larg\w*|big\w*|most|great\w*|top|low\w*|small\w*|least|few\w*|bottom)\b"
        )
        .captures_iter(&s.low)
        {
            if let Some(all) = c.get(0) {
                spans.push((all.start(), all.end(), Some(c.get(1).is_some())));
            }
        }
        for c in way.captures_iter(&s.low) {
            let Some(all) = c.get(0) else { continue };
            let inside = spans
                .iter()
                .any(|(a, b, _)| *a <= all.start() && all.end() <= *b);
            if s.free(all.start(), all.end()) && !inside {
                let high = if c.get(3).is_some() {
                    None
                } else {
                    Some(c.get(1).is_some())
                };
                spans.push((all.start(), all.end(), high));
            }
        }
        spans.sort_unstable();
        let keyed = !spans.is_empty();
        for (start, end, high) in spans {
            // A word right before a column is about that column; otherwise
            // it is about the column last named.
            let ahead = named
                .iter()
                .find(|(from, _, _)| *from >= end)
                .filter(|(from, _, _)| {
                    re!(r"(?-u)^ (?:(?:number|count|total|amount|figure|value|score|tally|order|sequence) (?:of|by|on) (?:the )?|\w+ )?$")
                        .is_match(s.text(end, *from))
                });
            let behind = named.iter().rev().find(|(_, to, _)| *to <= start);
            let &(_, _, col) = ahead.or(behind)?;
            if re!(r"(?-u)^(?: \w+)? last\b").is_match(s.after(end, 14)) {
                return None;
            }
            s.mark(start, end);
            if col == name {
                if high != Some(false) {
                    return None;
                }
                continue;
            }
            let key = out.iter_mut().find(|k| k.col == col)?;
            let Some(high) = high else {
                key.good = true;
                continue;
            };
            // Said of a key that has its way already, it was meant for another.
            if key.high.is_some() {
                return None;
            }
            key.high = Some(high);
        }
        s.takes(re!(r"(?-u)\b(?:rank\w*|sort\w*)\b"));
        s.touch(&[
            "first", "doesn't", "don't", "can't", "isn't", "aren't", "last",
        ]);
        // A column with its direction makes a key, whatever words lead to it.
        if keyed {
            s.vouch();
        }
    }
    Some((out, by_name))
}
