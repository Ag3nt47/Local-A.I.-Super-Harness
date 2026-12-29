//! The group with the best weighted mean, to a stated number of places.

use super::exact::{dec, fixed, round, whole};
use super::{bound, head_count, prose_of, refs, Cmp, Grid, Kind, Page, Prose, Sent, UNIT};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "average",
    "averaged",
    "averages",
    "mean",
    "weighted",
    "multiply",
    "multiplied",
    "multiplying",
    "multiplies",
    "divide",
    "divided",
    "dividing",
    "divides",
    "round",
    "rounded",
    "rounding",
    "rounds",
    "times",
    "total",
    "totals",
    "sum",
    "add",
    "adds",
    "added",
    "adding",
    "each",
    "every",
    "per",
    "whole",
    "also",
    "then",
    "too",
    "both",
    "where",
    "when",
    "if",
    "after",
    "once",
    "but",
    "while",
    "same",
    "count",
    "counts",
    "more",
];

/// The header named first after a place, within the clause, among the two
/// columns of figures.
fn next_named(s: &Sent, from: usize, cols: [(usize, &str); 2]) -> Option<usize> {
    let (_, end) = s.clause(from);
    let mut best: Option<(usize, usize)> = None;
    for (col, head) in cols {
        for (at, _) in s.phrase(head) {
            if at >= from && at < end && best.is_none_or(|(b, _)| at < b) {
                best = Some((at, col));
            }
        }
    }
    best.map(|(_, col)| col)
}

/// Which column of figures is the weight, as far as the wording says: the
/// one the sum of products is divided by, or the one named as the weight.
fn weight(prose: &Prose, grid: &Grid, a: usize, b: usize) -> Result<Option<usize>, ()> {
    let heads = [
        (a, grid.head.get(a).map_or("", String::as_str)),
        (b, grid.head.get(b).map_or("", String::as_str)),
    ];
    let mut found: Option<usize> = None;
    let mut add = |col: usize| -> Result<(), ()> {
        if found.is_some_and(|f| f != col) {
            return Err(());
        }
        found = Some(col);
        Ok(())
    };
    for s in &prose.sents {
        for m in re!(
            r"(?-u)\bdivid\w* (?:\w+ )?by\b|/|\bover\b|\bweighted (?:by|with|on|using)\b|\bweights? (?:=|:|is|are|being)"
        )
        .find_iter(&s.low)
        {
            if let Some(col) = next_named(s, m.end(), heads) {
                add(col)?;
            }
        }
        for (col, head) in heads {
            for (_, to) in s.phrase(head) {
                if re!(r"(?-u)^-weighted\b|^ as (?:the )?weights?\b").is_match(s.after(to, 16)) {
                    add(col)?;
                }
            }
        }
    }
    Ok(found)
}

struct Example {
    places: u32,
}

/// The reply shown by example, as in "District 4.27": a capitalised name,
/// one space, a figure with decimals.
fn example(prose: &Prose) -> Option<Example> {
    let mut found = None;
    for s in &prose.sents {
        let cued = s.has(re!(
            r"(?-u)\b(?:form|format|like|e\.g|example|such as|style|shaped|way|as in|instance|pattern|written|manner|model|reply|answer|look|looks)\b"
        ));
        for n in s.open(Kind::Plain) {
            let name = re!(r"(?-u)(?:^|[\s:(\x22])([A-Z][A-Za-z]*(?: [A-Z][a-z]+)?) $")
                .captures(s.raw.get(..n.from).unwrap_or(""))
                .and_then(|c| c.get(1))
                .map(|m| m.start());
            let text = s.text(n.from, n.to);
            let Some((_, part)) = text.split_once('.') else {
                continue;
            };
            let (true, Some(name), None) = (cued, name, &found) else {
                continue;
            };
            // "Oakham 4.12 The list is ...": more was run on without a stop.
            if re!(r"(?-u)^ [A-Z]").is_match(s.raw.get(n.to..).unwrap_or("")) {
                return None;
            }
            s.mark(name, n.to);
            s.takes(re!(r"(?-u)\b(?:only|just|first|then|between|one|single)\b"));
            s.touch(&["best", "top", "winner", "winning"]);
            found = Some(Example {
                places: u32::try_from(part.len()).ok()?,
            });
        }
    }
    found
}

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let width = grid.head.len();
    let figures: Vec<usize> = (0..width).filter(|&c| grid.is_number(c)).collect();
    let [a, b] = figures[..] else { return None };
    let texts: Vec<usize> = (0..width).filter(|c| !figures.contains(c)).collect();
    if texts.is_empty() || texts.len() > 2 || !texts.iter().all(|&c| grid.is_text(c)) {
        return None;
    }
    let repeats = |c: usize| grid.distinct(c).len() < grid.rows.len();
    let mut groups = texts.iter().copied().filter(|&c| repeats(c));
    let (Some(group), None) = (groups.next(), groups.next()) else {
        return None;
    };
    let prose = prose_of(page)?;
    head_count(&prose, &[grid.rows.len(), grid.distinct(group).len()]);
    let method = prose
        .sents
        .iter()
        .any(|s| s.has(re!(r"(?-u)\bweight|\bdivid|/")));
    if !method {
        return None;
    }
    // The weight: what the wording says, or failing that the column of counts.
    let counts = |c: usize| grid.is_whole(c);
    let by_shape = match (counts(a), counts(b)) {
        (true, false) => Some(a),
        (false, true) => Some(b),
        _ => None,
    };
    let said = weight(&prose, grid, a, b).ok()?;
    let w = match (said, by_shape) {
        (Some(s), Some(g)) if s != g => return None,
        (Some(s), _) => s,
        (None, Some(g)) => g,
        (None, None) => return None,
    };
    if !counts(w) {
        return None;
    }
    let v = if w == a { b } else { a };
    let weight_head = grid.head.get(w)?.as_str();
    let value_head = grid.head.get(v)?.as_str();

    for s in &prose.sents {
        s.takes(re!(r"(?-u)\bbefore (?:you|we) (?:start|begin)\b|\bonly (?:at|in) the (?:very )?end\b|\bonly (?:the|your) (?:final|last) (?:figure|result|answer|average)\b|\bas a (?:first|last) step\b"));
        // "not a plain average", "big stalls count for more": why it is weighted.
        s.takes(re!(
            r"(?-u)\b(?:don't|do not|not|never|rather than|instead of)(?: just| simply| merely| a| the)*(?: \w+)? averag\w*(?: of)?\b|\bcounts? for more\b|\b(?:can't|cannot|can not) (?:just |simply )?averag\w*\b"
        ));
        // "... because the classes are different sizes."
        if s.has(re!(r"(?-u)\b(?:are|have) (?:very )?(?:different|unequal|uneven) sizes?\b|\b(?:not|n't) (?:all )?the same size\b")) {
            s.touch(&["different", "not", "same"]);
        }
        // "Some wards look after many more patients than others."
        if s.has(re!(r"(?-u)\b(?:more|bigger|busier|larger|smaller) (?:\w+ )?than (?:others|the others|the rest)\b")) {
            s.touch(&["others"]);
        }
        // "Passengers were asked to mark their route out of 100."
        if s.has(re!(r"(?-u)\b(?:mark\w*|rat(?:e|ed|ing|ings)|scor(?:e|ed|es|ing)|grade[ds]?)\b[a-z' ]{0,40}\bout of 10{0,2}\b")) {
            s.touch(&[]);
        }
        // "rating = (members x rating, added up) / (members added up)".
        if s.has(re!(r"(?-u)=[ -~]*(?: x | \* )[ -~]*/")) {
            s.touch(&[]);
        }
        // What the sum is divided by: the weights together, not some count.
        for m in re!(r"(?-u)\bdivid\w* (?:[\w']+ ){0,6}?by\b").find_iter(&s.low) {
            // "Divide each rating by ...": it is the sum that is divided.
            if re!(r"(?-u)^divid\w* (?:each|every|its|their|the (?:score|rating|mark)s?)\b")
                .is_match(m.as_str())
            {
                return None;
            }
            let (_, end) = s.clause(m.end());
            let by = s.text(m.end(), end.max(m.end()));
            let weights = s.phrase(weight_head).iter().any(|(at, _)| *at >= m.end())
                || re!(r"(?-u)\bweights?\b|^ (?:the |that |this |its |their )?(?:total|sum|grand total|overall total)$|^ (?:that|this|it)$").is_match(by);
            if !weights {
                return None;
            }
        }
        if s.has(re!(r"(?-u)\bmultipl\w* by [a-z' ]*\b(?:total|sum)\b")) {
            return None;
        }
        if s.has(re!(r"(?-u)\b(?:weight(?:s|ed|ing)?|multipl\w+|divid\w+)\b")) {
            // "Instead, each score is multiplied by ..."
            s.takes(re!(r"(?-u)^instead\b"));
            s.touch(&[]);
        }
    }

    // How many places.
    let mut places: Option<u32> = None;
    for s in &prose.sents {
        for c in re!(
            r"(?-u)\b(one|two|three|four|\d) ?(?:decimal (?:places?|digits?|figures?)|decimals|decimal\b|d\.p\b\.?|dp\b)"
        )
        .captures_iter(&s.low)
        {
            let (Some(all), Some(n)) = (c.get(0), c.get(1)) else {
                continue;
            };
            let n = match n.as_str() {
                "one" => 1,
                "two" => 2,
                "three" => 3,
                "four" => 4,
                digits => u32::try_from(whole(digits)?).ok()?,
            };
            if places.is_some_and(|p| p != n) || !(1..=4).contains(&n) {
                return None;
            }
            places = Some(n);
            s.mark(all.start(), all.end());
            s.takes(re!(r"(?-u)\bnearest\b"));
            s.touch(&[]);
        }
    }
    let shown = example(&prose);
    let spaced = prose.sents.iter().any(|s| {
        let found = s.has(re!(
            r"(?-u)\b(?:a|one|single) space\b|\bspace between\b|\bfollowed by (?:a |its |the )"
        ));
        if found {
            s.takes(re!(r"(?-u)\b(?:only|just|first|then|between)\b"));
            s.touch(&["best", "top", "highest", "lowest"]);
        }
        found
    });
    let places = match (places, &shown) {
        (Some(p), Some(e)) if p != e.places => return None,
        (Some(p), _) => p,
        (None, Some(e)) => e.places,
        (None, None) => return None,
    };
    if shown.is_none() && !spaced {
        return None;
    }

    // The scale the values are marked on, when it is given.
    let mut scale: Option<i128> = None;
    for s in &prose.sents {
        s.takes(re!(r"(?-u)\b(?:was|were) asked to (?:mark|rate|score|grade) (?:their|the|each|every) (?:\w+ )?\w+\b"));
        for n in s.open(Kind::Plain) {
            if s.before(n.from, 7) == "out of " && n.value % UNIT == 0 {
                scale = Some(n.value);
                s.use_num(&n);
            }
        }
    }

    // The smallest sample that still counts.
    let mut least: Option<(Cmp, i128)> = None;
    for s in &prose.sents {
        for n in s
            .nums
            .iter()
            .filter(|n| matches!(n.kind, Kind::Plain | Kind::Word))
        {
            if !s.free(n.from, n.to) {
                continue;
            }
            let Some(cmp) = bound(s, n.from, n.to) else {
                continue;
            };
            let value = if n.kind == Kind::Word {
                n.value * UNIT
            } else {
                n.value
            };
            // The bound must be on the weights: no other column of figures in its clause.
            let (from, to) = s.clause(n.from);
            let near = |head: &str| s.phrase(head).iter().any(|(at, _)| (from..to).contains(at));
            if near(value_head) && !near(weight_head) || value % UNIT != 0 || least.is_some() {
                return None;
            }
            let drop = s.takes(re!(
                r"(?-u)\b(?:ignor\w+|skip\w*|exclud\w+|omit\w*|discard\w*|disregard\w*|drop\w*|remov\w+|leave (?:\w+ )?out|left out|leaving out|cross out|(?:do|does|are|is|should|must|did) ?(?:not|n't) (?:be )?(?:use|used|count|counted|trust|include|included|tell)\w*|don't (?:use|trust|count|include)|doesn't (?:really )?(?:tell|count)|too (?:thin|small|few)|not reliable|unreliable|out of it|filter(?:ed)? out|(?:not|never|\w+n't) (?:be |to be )?(?:taken into account|go in)|we do not use)\b"
            )) > 0;
            let keep = s.takes(re!(
                r"(?-u)\b(?:only|keep|kept|needs?|must have|required?|requires|qualif\w+|use|used|counts?|counted|includ\w+|consider\w*|filter)\b"
            )) > 0;
            // Small samples are what goes: the side kept is the high one.
            let kept = match (drop, keep, cmp.high()) {
                (true, false, false) | (true, true, false) => cmp.not(),
                (false, true, true) => cmp,
                _ => return None,
            };
            least = Some((kept, value));
            s.use_num(n);
            s.touch(&[
                "not", "no", "don't", "doesn't", "fewer", "less", "under", "below", "than",
                "least", "so", "since", "because", "really", "first",
            ]);
        }
    }

    // Which end is asked for.
    let (mut high, mut low) = (false, false);
    for s in &prose.sents {
        let top = s.takes(re!(
            r"(?-u)\b(?:highest|best|top|winner|winning|wins|greatest|strongest|did best|most (?:satisfied|happy|pleased|content|popular)|comes? out on top|comes? top|on top)\b"
        )) > 0;
        let top = top || s.has(re!(r"(?-u)\bcomes? out on top\b"));
        let bottom = s.takes(re!(r"(?-u)\b(?:lowest|worst|bottom|weakest|poorest)\b")) > 0;
        high |= top;
        low |= bottom;
        if top || bottom {
            s.touch(&["most", "first", "overall"]);
        }
    }
    if high == low {
        return None;
    }

    let mut values: Vec<&str> = grid.distinct(group);
    for &c in &texts {
        if c != group {
            values.extend(grid.cells(c));
        }
    }
    if prose
        .sents
        .iter()
        .any(|s| s.has(re!(r"(?-u)\b(?:not|never|\w+n't)(?: be)? used? only\b")))
    {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\b(?:sum\w*|add\w*|total\w*|together|up|over)\b[ -~]{0,60}\b(?:then|and) multipl\w* by\b|\b(?:should be|is|are) divide\b|\baverage (?:those|them|these)\b|\bmultipl\w+\b[ -~]*\bthen (?:all )?(?:together, then )?multipl\w+|\bmultipl\w+[ -~]*(?:sum|add|total|together)[ -~]*\bmultipl\w+|\brespected\b|\bthen multiplied by\b|\bsum is multiplied\b|\b(?:score|rating|mark|satisfaction|average|grade)(?: of each [a-z]+)? (?:is |be |should be )?divided by\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:not|don't|dont|doesn't|never|cannot|can't|cant)(?: be| to be)? (?:used?|count\w*|consider\w*|includ\w*|taken into account|go in|qualify|just|simply|trust|reliable)\b|\bnot a plain\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &values) {
        return None;
    }

    let mut names: Vec<&str> = Vec::new();
    let mut sums: Vec<(i128, i128)> = Vec::new();
    for row in &grid.rows {
        let (amount, score) = (dec(row.get(w)?)?, dec(row.get(v)?)?);
        let name = row.get(group).copied()?;
        if amount > 100_000 * UNIT || score > 100_000 * UNIT {
            return None;
        }
        if scale.is_some_and(|top| score > top) {
            return None;
        }
        if least.is_some_and(|(cmp, bound)| !cmp.holds(amount, bound)) {
            continue;
        }
        let at = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            sums.push((0, 0));
            names.len() - 1
        });
        let slot = sums.get_mut(at)?;
        *slot = (slot.0 + amount * score, slot.1 + amount * UNIT);
    }
    // Means compare exactly, as fractions; the rounded figures must still tell them apart.
    let mut scored: Vec<(&str, i128, i128)> = Vec::new();
    for (name, (top, bottom)) in names.iter().zip(sums) {
        if bottom == 0 {
            return None;
        }
        scored.push((name, top, bottom));
    }
    scored.sort_by(|x, y| {
        let way = (x.1 * y.2).cmp(&(y.1 * x.2));
        if high {
            way.reverse()
        } else {
            way
        }
    });
    let (best, next) = (scored.first()?, scored.get(1));
    let shown = round(best.1, best.2, places)?;
    if let Some(next) = next {
        let scale = 10i128.checked_pow(places)?;
        let floor = next.1.checked_mul(scale)? / next.2;
        let near = match round(next.1, next.2, places) {
            Some(rounded) => rounded == shown,
            None => floor == shown || floor + 1 == shown,
        };
        if near {
            return None;
        }
    }
    Some(format!("{} {}", best.0, fixed(shown, places)?))
}
