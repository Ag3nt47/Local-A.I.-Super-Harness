//! A shortlist: rows that pass a yes/no test and some bounds, put in
//! order by several columns, the first few names given.

use super::exact::dec;
use super::rank_rules::{joined, keys, labelled, mentions, stays_at, Limit};
use super::{bound, flag, head_count, json_reply, prose_of, refs, Cmp, Kind, Page, UNIT};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "if",
    "when",
    "where",
    "then",
    "still",
    "same",
    "also",
    "too",
    "both",
    "each",
    "every",
    "other",
    "another",
    "next",
    "again",
    "once",
    "after",
    "while",
    "but",
    "second",
    "either",
    "whole",
    "further",
    "though",
    "since",
    "because",
    "before",
    "between",
    "per",
    "count",
    "eligible",
    "qualify",
    "qualifies",
    "considered",
    "chosen",
    "acceptable",
    "shortlist",
    "level",
    "ties",
    "tie",
    "tied",
    "distinct",
    "highest-ranked",
    "break",
    "broken",
    "breaks",
    "breaking",
];

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let width = grid.head.len();
    let flags: Vec<usize> = (0..width).filter(|&c| grid.is_flag(c)).collect();
    let cols: Vec<usize> = (0..width)
        .filter(|&c| grid.is_number(c) && !flags.contains(&c))
        .collect();
    let texts: Vec<usize> = (0..width)
        .filter(|c| !flags.contains(c) && !cols.contains(c))
        .collect();
    let ([name], [marked]) = (&texts[..], &flags[..]) else {
        return None;
    };
    if !(2..=4).contains(&cols.len())
        || !grid.is_text(*name)
        || grid.distinct(*name).len() != grid.rows.len()
        || grid.rows.len() > 100
    {
        return None;
    }
    let prose = prose_of(page)?;
    for s in &prose.sents {
        // The names are strings anyway, and "top one first" is what ranking means.
        s.takes(re!(
            r"(?-u)\barray of strings\b|\b(?:best|top|highest) one first\b"
        ));
    }
    if !json_reply(&prose, true) {
        return None;
    }
    head_count(&prose, &[grid.rows.len()]);
    // The bounds, each on the column named nearest it.
    let mut limits: Vec<Limit> = Vec::new();
    for (i, s) in prose.sents.iter().enumerate() {
        let mut spots: Vec<(usize, usize, i128)> = s
            .nums
            .iter()
            .filter(|n| s.free(n.from, n.to))
            .filter_map(|n| match n.kind {
                Kind::Plain => Some((n.from, n.to, n.value)),
                Kind::Word => Some((n.from, n.to, n.value * UNIT)),
                _ => None,
            })
            .collect();
        for m in re!(r"(?-u)\b(?:one|two)\b").find_iter(&s.low) {
            let value = if m.as_str() == "one" { UNIT } else { 2 * UNIT };
            spots.push((m.start(), m.end(), value));
        }
        for (from, to, value) in spots {
            let Some(cmp) = bound(s, from, to).or_else(|| labelled(s, from)) else {
                continue;
            };
            let (start, end) = s.clause(from);
            let mut best: Option<(usize, usize)> = None;
            for &c in &cols {
                for (a, b) in mentions(s, grid, c) {
                    let gap = if b <= from {
                        from - b
                    } else {
                        a.saturating_sub(to)
                    };
                    // A column in the same part of the sentence comes before any other.
                    let gap = gap + if (start..end).contains(&a) { 0 } else { 1000 };
                    if best.is_none_or(|(g, _)| gap < g) {
                        best = Some((gap, c));
                    }
                }
            }
            let (_, col) = best?;
            if limits.iter().any(|l| l.col == col) {
                return None;
            }
            s.mark(from, to);
            limits.push(Limit {
                col,
                cmp,
                value,
                sent: i,
                at: from,
            });
        }
    }
    // How many names: "top five", "the six best", "which six".
    let mut many: Option<i128> = None;
    let mut set = |n: i128| -> Option<()> {
        if many.is_some_and(|m| m != n) {
            return None;
        }
        many = Some(n);
        Some(())
    };
    for s in &prose.sents {
        for c in re!(r"(?-u)\b(?:top|first|best) (two)\b|\b(one|two) (?:best|top|names)\b")
            .captures_iter(&s.low)
        {
            let (Some(all), Some(word)) = (c.get(0), c.get(1).or(c.get(2))) else {
                continue;
            };
            set(if word.as_str() == "one" { 1 } else { 2 })?;
            s.mark(all.start(), all.end());
        }
        for n in &s.nums {
            let count = match n.kind {
                Kind::Word => n.value,
                Kind::Plain if n.value % UNIT == 0 => n.value / UNIT,
                _ => continue,
            };
            let lead = re!(r"(?-u)\b(?:top|first|best|leading|pick|choose|select|which|the|find|name|shortlist|(?:team|panel|list|group|crew|squad|set|field|choice|party|table) of|need|want) $")
                .find(s.before(n.from, 16));
            let tail = re!(
                r"(?-u)^ (?:best|top|names|highest|strongest|people|(?:[a-z-]+ ){0,2}[a-z]+s)\b"
            )
            .find(s.after(n.to, 24));
            let bounded = re!(
                r"(?-u)(?:\b(?:least|most|than|over|under|above|below|minimum|maximum|minimum of|maximum of)|[<>=]) ?$"
            )
            .is_match(s.before(n.from, 12));
            let more = re!(r"(?-u)^ (?:or|and) (?:more|fewer|less|higher|lower|above|below|over|under|better|worse)\b")
                .is_match(s.after(n.to, 12));
            // "A week has six days" counts no names.
            let unit = re!(r"(?-u)^ (?:\w+ )?(?:days|weeks|months|years|hours|minutes|points|times|places|decimals)\b").is_match(s.after(n.to, 24));
            if unit || bounded || more || lead.is_none() && tail.is_none() || !s.free(n.from, n.to)
            {
                continue;
            }
            set(count)?;
            s.use_num(n);
            s.touch(&["best", "first", "top"]);
            let base = n.from - s.before(n.from, 16).len();
            if let Some(l) = lead.filter(|l| l.as_str().starts_with(['t', 'f', 'b'])) {
                s.mark(base + l.start(), base + l.end());
            }
            if let Some(t) = tail.filter(|t| [" best", " top"].contains(&t.as_str())) {
                s.mark(n.to + t.start(), n.to + t.end());
            }
        }
    }
    let many = usize::try_from(many?).ok()?;
    let limited: Vec<usize> = limits.iter().map(|l| l.sent).collect();
    let (mut keys, by_name) = keys(&prose, grid, &cols, *name, &limited)?;
    // Each bound speaks of who stays or of who goes: the side kept must be
    // the side the ordering calls better.
    let mut tests: Vec<(usize, Cmp, i128)> = Vec::new();
    // Every condition by sentence: where it stands and whether it says who stays.
    let mut spots: Vec<(usize, usize, bool)> = Vec::new();
    for l in &limits {
        let s = prose.sents.get(l.sent)?;
        let implied = keys
            .iter()
            .find(|k| k.col == l.col)
            .and_then(|k| k.high)
            .map(|high| l.cmp.high() == high);
        let stays = match (implied, stays_at(s, l.at)) {
            (Some(a), Some(b)) if a != b => return None,
            (Some(a), _) => a,
            (None, Some(b)) => b,
            (None, None) => return None,
        };
        spots.push((l.sent, l.at, stays));
        tests.push((l.col, if stays { l.cmp } else { l.cmp.not() }, l.value));
    }
    for &i in &limited {
        let s = prose.sents.get(i)?;
        for c in &cols {
            for (from, to) in mentions(s, grid, *c) {
                // "a verified score" is not the score of the table.
                let lead = s
                    .before(from, 16)
                    .trim_end()
                    .rsplit(' ')
                    .next()
                    .unwrap_or("");
                if lead.ends_with("ed")
                    && !["need", "required", "needed", "allowed", "recorded"].contains(&lead)
                {
                    return None;
                }
                s.mark(from, to);
            }
        }
        s.takes(re!(
            r"(?-u)\b(?:only|drop\w*|exclud\w+|remov\w+|reject\w*|eliminat\w+|disqualif\w+|discard\w*|ignor\w+|skip\w*|rules? (?:\w+ )?out|ruled out)\b"
        ));
        s.touch(&[
            "max", "min", "not", "no", "nor", "nobody", "none", "without", "never", "hasn't",
            "haven't", "isn't", "doesn't", "don't", "first", "average", "averages",
        ]);
    }
    // "better" means the side the bound keeps.
    for key in &mut keys {
        let kept = tests.iter().find(|t| t.0 == key.col).map(|t| t.1.high());
        // The best rating is the highest one; the best time might not be.
        if key.high.is_none()
            && key.good
            && grid
                .head
                .get(key.col)
                .is_some_and(|h| ["rating", "stars"].contains(&h.as_str()))
        {
            key.high = Some(true);
        }
        match (key.high, key.good, kept) {
            (Some(high), _, Some(kept)) if high != kept => return None,
            (None, true, Some(kept)) => key.high = Some(kept),
            (None, _, _) => return None,
            _ => {}
        }
    }
    if cols
        .iter()
        .any(|c| !keys.iter().any(|k| k.col == *c) && !tests.iter().any(|t| t.0 == *c))
    {
        return None;
    }
    // The yes/no column: only "yes" stays.
    let mut tested = false;
    let without = [
        format!("un{}", grid.head.get(*marked)?),
        format!("non {}", grid.head.get(*marked)?),
    ];
    for (i, s) in prose.sents.iter().enumerate() {
        // "Uninsured plumbers can't be considered."
        for (from, to) in without.iter().flat_map(|w| s.phrase(w)) {
            if stays_at(s, from) != Some(false) {
                return None;
            }
            spots.push((i, from, false));
            tested = true;
            s.mark(from, to);
            s.touch(&["not", "no", "cannot", "can't", "never", "nobody", "none"]);
        }
        for (from, to) in mentions(s, grid, *marked) {
            if !s.free(from, to) {
                continue;
            }
            let (start, _) = s.clause(from);
            let lead = s.text(start.max(from.saturating_sub(30)), from);
            let said = re!(
                r"(?-u)^ ?(?:=|:|is|must be|column is|says|reads|of) ?(yes|no|true|false|y|n)\b"
            )
            .captures(s.after(to, 16))
            .and_then(|c| flag(c.get(1)?.as_str()));
            let denied = re!(r"(?-u)\b(?:not|without|no|lacks?|lacking|missing|never|\w+n't)\b")
                .is_match(lead)
                || re!(r"(?-u)^(?: \w+)? (?:not|missing|absent|lacking|\w+n't)\b")
                    .is_match(s.after(to, 20));
            if denied && said.is_some() {
                return None;
            }
            let stays = stays_at(s, from).unwrap_or(true);
            spots.push((i, from, stays));
            if said.unwrap_or(!denied) != stays {
                return None;
            }
            tested = true;
            s.mark(start.max(from.saturating_sub(30)), to);
            s.takes(re!(r"(?-u)\b(?:only|drop\w*|exclud\w+|remov\w+|reject\w*|eliminat\w+|disqualif\w+|discard\w*)\b|= ?(?:yes|true|y)\b"));
            s.touch(&[
                "not", "no", "without", "never", "hasn't", "haven't", "isn't", "doesn't", "don't",
                "first", "cannot", "can't",
            ]);
        }
    }
    if !tested {
        return None;
    }
    spots.sort_unstable();
    for (i, s) in prose.sents.iter().enumerate() {
        let here: Vec<(usize, bool)> = spots
            .iter()
            .filter(|p| p.0 == i)
            .map(|p| (p.1, p.2))
            .collect();
        if !joined(s, &here) {
            return None;
        }
    }
    for s in &prose.sents {
        if s.has(re!(r"(?-u)\bjson\b")) {
            s.takes(re!(r"(?-u)\b(?:rank\w*|sort\w*)\b"));
            s.takes(re!(r"(?-u)\b(?:best|top|highest)(?: one| name)? first\b|\bfrom (?:first|best|top) to (?:last|worst|bottom)\b"));
            s.touch(&["best", "first", "top", "most", "highest", "then"]);
        }
    }
    let values: Vec<&str> = grid.cells(*name).collect();
    for s in &prose.sents {
        for (from, _) in mentions(s, grid, *marked) {
            if !s.any(&["except", "unless", "barring"]) {
                s.turned_before(from);
            }
        }
    }
    if prose.against(re!(
        r"(?-u)\b(?:other|another|different|wrong|opposite) (?:order|way)\b|^group\b|\bgroup (?:the|them|by)\b|\b(?:order of the (?:table|list)|table order|list order|as listed)\b|\barrays? of (?:groups|pairs|arrays|objects|lists|sets)\b|\b(?:highest|lowest|fewest|most|best|smallest|largest|fewer|higher|lower) second\b|\b(?:initials|surnames?|first names?|last names?|positions|random)\b|\b(?:remove|drop|cross out|exclude|reject) no\b|\b(?:most|highest|best|more|higher|better|fewest|lowest)\b[a-z ]* at the (?:very )?(?:bottom|end|foot)\b|[a-z)] last$|[a-z)] last[,;)]|\b(?:each|every one|along|together|all) with (?:its|their|the|his|her|an?)\b|\balongside\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:no|without)(?: any)? [a-z]+ (?:who|whose)\b|\bno[- ]shows?\b|\bno (?:person|one|body|[a-z]+) (?:shall|may|can|will|should|is to)(?: be)?\b|\b(?:don't|dont|do not|doesn't|does not) want (?:anyone|anybody|any)\b|\bnor any [a-z]+\b|\b(?:doesn't|does not|don't) (?:split|settle|separate|decide|help)\b|\bnothing between (?:them|the two|two)\b|\bnobody can\b|\b(?:no one|nobody|noone) (?:with|whose|who|without)\b|\bif [a-z ]+ (?:says|is|reads) no\b|= ?no\b|\b(?:isn't|not|are not) acceptable\b|\b(?:cannot|can't|can not) be (?:chosen|considered|picked|selected)\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &values) {
        return None;
    }
    let mut kept: Vec<(Vec<i128>, &str)> = Vec::new();
    for row in &grid.rows {
        if !flag(row.get(*marked)?)? {
            continue;
        }
        let value = |c: usize| dec(row.get(c).copied()?);
        let mut passes = true;
        for (col, cmp, bound) in &tests {
            passes &= cmp.holds(value(*col)?, *bound);
        }
        if !passes {
            continue;
        }
        let mut sort = Vec::new();
        for key in &keys {
            let v = value(key.col)?;
            sort.push(if key.high? { -v } else { v });
        }
        kept.push((sort, row.get(*name).copied()?));
    }
    kept.sort();
    // Without the names as a last key, equal rows have no order.
    if !by_name
        && kept
            .windows(2)
            .any(|w| w.first().map(|a| &a.0) == w.get(1).map(|b| &b.0))
    {
        return None;
    }
    if many == 0 || kept.len() < many {
        return None;
    }
    let names: Vec<&str> = kept.iter().take(many).map(|k| k.1).collect();
    serde_json::to_string(&names).ok()
}
