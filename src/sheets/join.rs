//! Totals per group where each record's price and group come from lookup tables.

use super::exact::{dec, show, UNIT};
use super::text::{cell, group, intro, list, reply, same_word, set, table, taken, Doc, Table};

#[derive(Default)]
struct Rules {
    /// (link column, what the linked table supplies)
    lookups: Vec<(String, String)>,
    keep: Option<Vec<String>>,
    keep_only: bool,
    drop: Option<Vec<String>>,
    /// (measure, factor, factor)
    product: Option<(String, String, String)>,
    /// (group word, measure, whole numbers asked for)
    form: Option<(String, String, bool)>,
    /// (group word, measure, shown with zero)
    empty: Option<(String, String, bool)>,
}

fn words(text: &str) -> Option<Vec<String>> {
    let items = list(text);
    (!items.is_empty()
        && items
            .iter()
            .all(|w| w.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')))
    .then(|| items.iter().map(|w| w.to_ascii_lowercase()).collect())
}

fn read(text: &str, rules: &mut Rules) -> Option<()> {
    if let Some(rest) = reply(text) {
        let c = re!(
            r"(?i-u)^a json object (?:mapping|that maps|which maps) each (\w+) to (?:its|the|their) (?:total |summed |combined |overall )?(\w+)(,? as (?:a |an )?(?:whole number|integer)s?|,? in whole (?:dollars|pounds|euros|units))?$"
        )
        .captures(rest)
        .or_else(|| {
            re!(
                r"(?i-u)^a json object keyed by (\w+),? with (?:its |the |each )?(?:total |summed |combined |overall )?(\w+) as (?:the |its )?values?(,? as (?:a |an )?(?:whole number|integer)s?|,? in whole (?:dollars|pounds|euros|units))?$"
            )
            .captures(rest)
        })?;
        let whole = c.get(3).is_some();
        return set(
            &mut rules.form,
            (group(&c, 1).into(), group(&c, 2).into(), whole),
        );
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:(?:a|an|any|every|each) )?(\w+) (?:that has|which has|that have|which have|with) \w+ but no (\w+) (?:must|should|has to|have to) (?:still )?(?:appear|be included|be listed|be shown|be present)(?: in the (?:object|result|output))? (?:with|as) (?:a )?(?:0|zero)$"
    )
    .captures(text)
    {
        return set(&mut rules.empty, (group(&c, 1).into(), group(&c, 2).into(), true));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:leave out|omit|skip|do not include|don't include) (?:any |every |all )?(\w+) (?:with|that has|that have) no (\w+)$"
    )
    .captures(text)
    {
        return set(&mut rules.empty, (group(&c, 1).into(), group(&c, 2).into(), false));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:a|an|each|every|the) \w+'s (\w+) (?:is|equals) (?:the |its )?(?:number of )?([\w ]+?) (?:times|multiplied by) (?:the |its )?([\w ]+)$"
    )
    .captures(text)
    .or_else(|| {
        re!(
            r"(?i-u)^(?:the )?(\w+) (?:for|of|from) (?:a|an|each|every) \w+ (?:is|equals) (?:the |its )?(?:number of )?([\w ]+?) (?:times|multiplied by) (?:the |its )?([\w ]+)$"
        )
        .captures(text)
    }) {
        let found = (group(&c, 1).into(), group(&c, 2).into(), group(&c, 3).into());
        return set(&mut rules.product, found);
    }
    if let Some(c) =
        re!(r"(?i-u)^(?:count|include|use|keep) ([\w, -]+?) \w+,? but not ([\w, -]+?) \w+$")
            .captures(text)
    {
        set(&mut rules.keep, words(group(&c, 1))?)?;
        return set(&mut rules.drop, words(group(&c, 2))?);
    }
    if let Some(c) = re!(r"(?i-u)^only ([\w, -]+?) \w+ count$").captures(text) {
        rules.keep_only = true;
        return set(&mut rules.keep, words(group(&c, 1))?);
    }
    if let Some(c) =
        re!(r"(?i-u)^(?:count|include|use|keep)( only)? ([\w, -]+?) \w+$").captures(text)
    {
        rules.keep_only = c.get(1).is_some();
        return set(&mut rules.keep, words(group(&c, 2))?);
    }
    if let Some(c) =
        re!(r"(?i-u)^(?:ignore|skip|exclude|leave out|drop|disregard|omit) ([\w, -]+?) \w+$")
            .captures(text)
    {
        return set(&mut rules.drop, words(group(&c, 1))?);
    }
    if let Some(c) = re!(r"(?i-u)^([\w, -]+?) \w+ (?:do not|don't) count$").captures(text) {
        return set(&mut rules.drop, words(group(&c, 1))?);
    }
    if let Some(c) = re!(r"(?i-u)^([\w, -]+?) \w+ count$").captures(text) {
        return set(&mut rules.keep, words(group(&c, 1))?);
    }
    // "Look up each booking's class for the price and its member for the area."
    let parts: Vec<&str> = re!(r"(?i-u),? and ").split(text).collect();
    let mut found = Vec::new();
    for part in &parts {
        let c = re!(
            r"(?i-u)^(?:for (?:each|every) \w+,? )?(?:look up |use |take )?(?:each \w+'s|every \w+'s|the \w+'s|its|their) (\w+) (?:for|to get|to find|gives|sets|tells you|determines|shows|supplies|provides) (?:the |its )?([\w ]+)$"
        )
        .captures(part)?;
        found.push((group(&c, 1).into(), group(&c, 2).into()));
    }
    rules.lookups.extend(found);
    Some(())
}

/// A factor names a column outright, or as "price per seat" for a column "price".
fn named(header: &str, phrase: &str) -> bool {
    let phrase = phrase.to_ascii_lowercase();
    let per_one = |rest: &str| {
        rest.strip_prefix(" per ")
            .is_some_and(|unit| !unit.contains(' '))
    };
    same_word(header, &phrase) || phrase.strip_prefix(header).is_some_and(per_one)
}

/// Where a value for a record comes from: the record itself or a linked table.
#[derive(Clone, Copy, PartialEq)]
struct Source {
    /// Index into the lookups, or None for the record's own table.
    via: Option<usize>,
    col: usize,
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    if !task.contains("JSON object") || !(2..=3).contains(&doc.data.len()) {
        return None;
    }
    let tables: Vec<Table> = doc.data.iter().map(|b| table(b)).collect::<Option<_>>()?;
    let mut rules = Rules::default();
    let refs: Vec<&Table> = tables.iter().collect();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if sentence.ask {
            return None;
        }
        if read(&sentence.text, &mut rules).is_none() && !(i == 0 && intro(sentence, &taken(&refs)))
        {
            return None;
        }
    }
    let (unit, measure, whole) = rules.form?;
    let (made, first, second) = rules.product?;
    if !same_word(&made, &measure)
        || rules.lookups.is_empty()
        || rules.lookups.len() + 1 != tables.len()
    {
        return None;
    }
    // The records are in the one table that holds every link column.
    let mut holders = tables
        .iter()
        .filter(|t| rules.lookups.iter().all(|(link, _)| t.col(link).is_some()));
    let (records, None) = (holders.next()?, holders.next()) else {
        return None;
    };
    let mut links: Vec<(usize, &Table)> = Vec::new();
    for (link, _) in &rules.lookups {
        let col = records.col(link)?;
        let mut fits = tables.iter().filter(|t| {
            !std::ptr::eq(*t, records) && records.cells(col).all(|v| t.cells(0).any(|k| k == v))
        });
        let (target, None) = (fits.next()?, fits.next()) else {
            return None;
        };
        let unique = target
            .cells(0)
            .enumerate()
            .all(|(i, k)| !target.cells(0).skip(i + 1).any(|o| o == k));
        if !unique
            || links
                .iter()
                .any(|(c, t)| *c == col || std::ptr::eq(*t, target))
        {
            return None;
        }
        links.push((col, target));
    }
    let find = |phrase: &str| -> Option<Source> {
        let mut hits = Vec::new();
        for (c, name) in records.head.iter().enumerate() {
            if named(name, phrase) && !links.iter().any(|(l, _)| *l == c) {
                hits.push(Source { via: None, col: c });
            }
        }
        for (i, (_, target)) in links.iter().enumerate() {
            for (c, name) in target.head.iter().enumerate().skip(1) {
                if named(name, phrase) {
                    hits.push(Source {
                        via: Some(i),
                        col: c,
                    });
                }
            }
        }
        let [one] = hits[..] else { return None };
        Some(one)
    };
    let factors = [find(&first)?, find(&second)?];
    if factors[0] == factors[1] {
        return None;
    }
    // Each lookup either feeds a factor or names the group; exactly one names the group.
    let mut grouping = None;
    for (i, (_, supplies)) in rules.lookups.iter().enumerate() {
        match factors.iter().find(|f| f.via == Some(i)) {
            Some(f) if find(supplies) == Some(*f) => {}
            Some(_) => return None,
            None if same_word(supplies, &unit) => set(&mut grouping, i)?,
            None => return None,
        }
    }
    let by = grouping?;
    let (_, places) = *links.get(by)?;
    let label = |h: &String| matches!(h.as_str(), "name" | "title" | "label" | "id");
    let group_col = match places.col(&unit) {
        Some(c) if c > 0 => c,
        Some(_) => return None,
        None => {
            // The word differs from the header: accept only when one column can be meant.
            let mut loose =
                (1..places.head.len()).filter(|&c| places.head.get(c).is_some_and(|h| !label(h)));
            let (c, None) = (loose.next()?, loose.next()) else {
                return None;
            };
            c
        }
    };
    if places.is_number(group_col) {
        return None;
    }
    if let Some((word, what, _)) = &rules.empty {
        if !same_word(word, &unit) || !same_word(what, &measure) {
            return None;
        }
    }
    // The state column is the one the keep and drop words are drawn from.
    let keep = rules.keep.unwrap_or_default();
    let drop = rules.drop.unwrap_or_default();
    if keep.iter().any(|k| drop.contains(k)) {
        return None;
    }
    let state = if keep.is_empty() && drop.is_empty() {
        None
    } else {
        // Every state the rules name must occur, so a misspelt one cannot pass unseen.
        let mentions = |c: usize| {
            keep.iter()
                .chain(&drop)
                .all(|w| records.cells(c).any(|v| w.eq_ignore_ascii_case(v)))
        };
        let mut cols = (0..records.head.len()).filter(|&c| mentions(c));
        let (col, None) = (cols.next()?, cols.next()) else {
            return None;
        };
        if links.iter().any(|(l, _)| *l == col) || factors.contains(&Source { via: None, col }) {
            return None;
        }
        Some(col)
    };
    let mut names: Vec<&str> = Vec::new();
    for place in places.cells(group_col) {
        if place.is_empty() {
            return None;
        }
        if !names.contains(&place) {
            names.push(place);
        }
    }
    let mut totals = vec![0i128; names.len()];
    for row in &records.rows {
        if let Some(col) = state {
            let value = cell(row, col).to_ascii_lowercase();
            let (kept, dropped) = (keep.contains(&value), drop.contains(&value));
            // A state the rules never mention is only settled by "only" or a lone drop list.
            let counted = match (kept, dropped) {
                (true, _) => true,
                (false, true) => false,
                (false, false) if keep.is_empty() || rules.keep_only => keep.is_empty(),
                _ => return None,
            };
            if !counted {
                continue;
            }
        }
        let linked = |i: usize| -> Option<&Vec<&str>> {
            let (col, target) = *links.get(i)?;
            let key = cell(row, col);
            target.rows.iter().find(|r| r.first() == Some(&key))
        };
        let value = |source: Source| -> Option<i128> {
            match source.via {
                None => dec(cell(row, source.col)),
                Some(i) => dec(linked(i)?.get(source.col)?),
            }
        };
        let amount = value(factors[0])?.checked_mul(value(factors[1])?)?;
        let name = linked(by)?.get(group_col)?;
        let slot = totals.get_mut(names.iter().position(|n| n == name)?)?;
        *slot = slot.checked_add(amount)?;
    }
    let mut out = serde_json::Map::new();
    for (name, total) in names.iter().zip(totals) {
        if total == 0 {
            match rules.empty {
                Some((_, _, true)) => {}
                Some((_, _, false)) => continue,
                None => return None,
            }
        }
        // Totals carry two decimal scales; a whole-number reply must come out whole.
        let exact = if whole { UNIT * UNIT } else { UNIT };
        if total % exact != 0 {
            return None;
        }
        let shown = if whole {
            (total / exact).to_string()
        } else {
            show(total / UNIT)
        };
        out.insert((*name).to_string(), serde_json::from_str(&shown).ok()?);
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
