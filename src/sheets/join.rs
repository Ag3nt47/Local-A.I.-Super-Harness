//! Totals per group where each record's price and group come from lookup tables.

use super::exact::{dec, show, UNIT};
use super::lex::{each, idle, Named, Sent};
use super::text::{cell, same_word, set, table, Doc, Table};

/// A column in one of the tables.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    table: usize,
    col: usize,
}

#[derive(Clone, Default)]
struct Rules {
    /// The two columns multiplied for a record's amount.
    product: Option<(Place, Place)>,
    /// (state as written in lower case, counted)
    states: Vec<(String, bool)>,
    /// States not mentioned do not count.
    only: bool,
    /// (whole numbers asked for, headers named in the reply)
    form: Option<(bool, Vec<String>)>,
    /// Groups with nothing to show are listed with zero (true) or left out.
    empty: Option<bool>,
    /// Headers used as the name of the amount worked out for a record.
    result: Vec<String>,
}

struct Sheet<'a> {
    tables: Vec<Table<'a>>,
    records: usize,
    /// (record column, linked table)
    links: Vec<(usize, usize)>,
}

impl Sheet<'_> {
    fn get(&self, place: Place) -> Option<&Table<'_>> {
        self.tables.get(place.table)
    }

    fn numeric(&self, place: Place) -> bool {
        self.get(place).is_some_and(|t| t.is_number(place.col))
    }

    fn linked(&self, table: usize) -> bool {
        self.links.iter().any(|(_, t)| *t == table)
    }

    /// Columns that can be multiplied: figures in the records or in a linked table.
    fn factors(&self) -> Vec<Place> {
        let mut out = Vec::new();
        for (t, table) in self.tables.iter().enumerate() {
            for col in 1..table.head.len() {
                let place = Place { table: t, col };
                let link = t == self.records && self.links.iter().any(|(c, _)| *c == col);
                if !link && self.numeric(place) {
                    out.push(place);
                }
            }
        }
        out
    }

    /// Record columns of repeated words, which is where a state would be.
    fn state_cols(&self) -> Vec<usize> {
        let Some(records) = self.tables.get(self.records) else {
            return Vec::new();
        };
        (1..records.head.len())
            .filter(|&c| {
                !self.links.iter().any(|(l, _)| *l == c)
                    && !records.is_number(c)
                    && records.cells(c).all(|v| {
                        !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
                    })
            })
            .collect()
    }

    fn states(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(records) = self.tables.get(self.records) {
            for c in self.state_cols() {
                for v in records.cells(c) {
                    let v = v.to_ascii_lowercase();
                    if !out.contains(&v) {
                        out.push(v);
                    }
                }
            }
        }
        out
    }
}

/// Finds the record table: the one whose columns point at every other table's keys.
fn sheet<'a>(tables: Vec<Table<'a>>) -> Option<Sheet<'a>> {
    let unique = |t: &Table| {
        t.cells(0)
            .enumerate()
            .all(|(i, k)| !k.is_empty() && !t.cells(0).skip(i + 1).any(|o| o == k))
    };
    let mut found = None;
    for (r, records) in tables.iter().enumerate() {
        let mut links = Vec::new();
        let mut whole = true;
        for (t, target) in tables.iter().enumerate() {
            if t == r {
                continue;
            }
            let mut cols = (1..records.head.len())
                .filter(|&c| records.cells(c).all(|v| target.cells(0).any(|k| k == v)));
            match (cols.next(), cols.next()) {
                (Some(col), None) if unique(target) => links.push((col, t)),
                _ => whole = false,
            }
        }
        let distinct = links
            .iter()
            .enumerate()
            .all(|(i, (c, _))| !links.iter().skip(i + 1).any(|(o, _)| o == c));
        if whole && distinct && !links.is_empty() {
            if found.is_some() {
                return None;
            }
            found = Some((r, links));
        }
    }
    let (records, links) = found?;
    Some(Sheet {
        tables,
        records,
        links,
    })
}

fn states(sent: &mut Sent, all: &[String], rules: &mut Rules) -> Option<()> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        State(usize),
        Counted(bool),
    }
    let mut marks: Vec<(usize, Mark)> = Vec::new();
    for i in 0..sent.len() {
        if let Some(s) = all.iter().position(|s| s == sent.word(i)) {
            marks.push((sent.at(i), Mark::State(s)));
            sent.mark_words(i, i + 1);
        }
    }
    if marks.is_empty() {
        return None;
    }
    for hit in sent.takes(re!(
        r"(?-u)\b(?:do not|don't|does not|doesn't|are not|aren't|is not|isn't|never|not|no longer|must not|should not)(?: be| to be)?(?: counted| count| included| include| used| use| kept| keep| considered| consider)?\b|\b(?:ignor\w+|skip\w*|exclud\w+|drop\w*|omit\w*|disregard\w*|discard\w*|leave out|left out|leaving out)\b"
    )) {
        marks.push((hit.from, Mark::Counted(false)));
    }
    for hit in sent.takes(re!(
        r"(?-u)\b(?:both )?(?:counts?|counted|includ\w+|keep|kept|consider\w*|qualif\w+|are valid|is valid|are eligible)\b"
    )) {
        marks.push((hit.from, Mark::Counted(true)));
    }
    // "a don't count, but b do": the closing word stands for the verb denied before.
    let denied =
        re!(r"(?-u)\b(?:do not|don't|does not|doesn't) (?:count|qualify)\b").is_match(sent.text());
    if denied {
        if let Some(hit) = sent.take(re!(r"(?-u)\b(?:do|does)$")) {
            marks.push((hit.from, Mark::Counted(true)));
        }
    }
    let only = sent.take(re!(r"(?-u)\bonly\b")).is_some();
    // In "a and b", both must be states: a misspelt one would otherwise go unseen.
    for i in 0..sent.len() {
        let state = |k: usize| all.iter().any(|s| s == sent.word(k));
        if state(i) && matches!(sent.word(i + 1), "and" | "or") && sent.free(i + 2) {
            return None;
        }
        if i >= 2
            && state(i)
            && matches!(sent.word(i - 1), "and" | "or")
            && sent.free(i - 2)
            && !(i >= 3 && state(i - 3))
        {
            return None;
        }
    }
    marks.sort_by_key(|m| m.0);
    // A cue before its states governs what follows; one after them, what came before.
    let mut found: Vec<(usize, bool)> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    let mut current: Option<bool> = None;
    let mut governed = true;
    for (_, mark) in &marks {
        match *mark {
            Mark::State(s) => match current {
                Some(counted) => {
                    found.push((s, counted));
                    governed = true;
                }
                None => waiting.push(s),
            },
            Mark::Counted(counted) => {
                if !governed {
                    return None;
                }
                if waiting.is_empty() {
                    current = Some(counted);
                    governed = false;
                } else {
                    found.extend(waiting.drain(..).map(|s| (s, counted)));
                    current = None;
                }
            }
        }
    }
    if !waiting.is_empty() || !governed || found.is_empty() {
        return None;
    }
    if !sent.clean(&["but", "while", "whereas", "if", "when", "where"], &[]) {
        return None;
    }
    for (s, counted) in found {
        let state = all.get(s)?;
        if rules.states.iter().any(|(known, _)| known == state) {
            return None;
        }
        rules.states.push((state.clone(), counted));
    }
    rules.only |= only;
    Some(())
}

fn read(sent: &mut Sent, sheet: &Sheet, states_known: &[String], rules: &mut Rules) -> Option<()> {
    let heads: Vec<(usize, &str)> = sheet
        .tables
        .iter()
        .enumerate()
        .flat_map(|(t, table)| {
            table
                .head
                .iter()
                .enumerate()
                .map(move |(c, h)| (t * 100 + c, h.as_str()))
        })
        .collect();
    let named: Vec<Named> = sent.named(&heads);
    let place = |n: &Named| Place {
        table: n.col / 100,
        col: n.col % 100,
    };
    let state_names: Vec<&str> = states_known.iter().map(String::as_str).collect();
    if sent.ask {
        // A question that only says what is wanted; the reply sentence says how.
        sent.take(re!(r"(?-u)\bhow much\b"))?;
        sent.period();
        let figures = sheet.factors();
        if named.iter().any(|n| figures.contains(&place(n))) {
            return None;
        }
        for n in &named {
            sent.mark_named(n);
        }
        return sent.clean(&[], &state_names).then_some(());
    }
    if sent.replies() && sent.has(re!(r"(?-u)\bjson\b")) {
        sent.take(re!(r"(?-u)\bjson (?:object|dictionary|map)\b"))?;
        sent.bare();
        let whole = sent
            .take(re!(
                r"(?-u)\b(?:whole numbers?|integers?|whole (?:dollars|pounds|euros|units))\b"
            ))
            .is_some();
        let mut words = Vec::new();
        for n in &named {
            let head = sheet.get(place(n))?.head.get(n.col % 100)?;
            words.push(head.clone());
            sent.mark_named(n);
        }
        const ALLOW: [&str; 11] = [
            "only", "just", "nothing", "else", "but", "other", "should", "alone", "solely",
            "simply", "where",
        ];
        if !sent.clean(&ALLOW, &state_names) {
            return None;
        }
        return set(&mut rules.form, (whole, words));
    }
    if states(&mut Sent::new_like(sent), states_known, rules).is_some() {
        return Some(());
    }
    if sent
        .take(re!(
            r"(?-u)\b(?:times|multiplied by|multiply|multiplying|product of)\b|\*"
        ))
        .is_some()
    {
        let all = sheet.factors();
        let mut used: Vec<Place> = Vec::new();
        // "The fee for a loan is kits times fee": the first "fee" is the name of
        // the result, which the reply may then use, and not one of the factors.
        let is = sent
            .find(&["is", "are", "equals", "equal", "means"])
            .first()
            .map_or(0, |&i| i);
        for n in &named {
            if n.end <= is {
                if let Some(head) = sheet.get(place(n)).and_then(|t| t.head.get(n.col % 100)) {
                    rules.result.push(head.clone());
                }
                sent.mark_named(n);
                continue;
            }
            let p = place(n);
            if all.contains(&p) && !used.contains(&p) {
                used.push(p);
            }
            sent.mark_named(n);
        }
        // With only two figures to choose from, naming one of them is enough.
        let pair = match (&used[..], &all[..]) {
            ([a, b], _) => (*a, *b),
            ([_], [a, b]) => (*a, *b),
            _ => return None,
        };
        if !sent.clean(&["per", "by", "together"], &state_names) {
            return None;
        }
        return set(&mut rules.product, pair);
    }
    let zero = sent.takes(re!(r"(?-u)\b(?:0|zero)\b"));
    let none = sent.takes(re!(r"(?-u)\b(?:no|nothing|none|without|not any|empty)\b"));
    if !zero.is_empty() || !none.is_empty() {
        // What to do with a group that has nothing to show.
        let omit = sent.takes(re!(
            r"(?-u)\b(?:leave out|left out|leave off|omit\w*|skip\w*|drop\w*|exclud\w+|(?:do not|don't|should not|must not|need not|not)(?: be)? (?:include|included|list|listed|show|shown|report|reported|appear|mention|mentioned))\b"
        ));
        let show = sent.takes(re!(
            r"(?-u)\b(?:appears?|listed|list|included?|shown?|present|kept|keep|reported|report|given?|stays?|remains?|gets?|output)\b"
        ));
        let shown = match (omit.is_empty(), show.is_empty(), zero.is_empty()) {
            (false, true, true) => false,
            (true, false, false) => true,
            _ => return None,
        };
        // "Without a 0" and the like would turn the rule round.
        if none.is_empty() && !shown || shown && sent.text().contains("without") {
            return None;
        }
        for n in &named {
            sent.mark_named(n);
        }
        if !sent.clean(
            &[
                "but", "should", "where", "when", "whenever", "if", "though", "although",
            ],
            &state_names,
        ) {
            return None;
        }
        return set(&mut rules.empty, shown);
    }
    // A sentence that says which table supplies what, in words alone.
    let link = named.iter().any(|n| {
        let p = place(n);
        p.table == sheet.records && sheet.links.iter().any(|(c, _)| *c == p.col)
    });
    // Or one that speaks of the records as such: "every order points to both".
    let title = sheet.tables.get(sheet.records).map(|t| t.title.as_str());
    let about = (0..sent.len()).any(|i| title.is_some_and(|t| same_word(t, sent.word(i))));
    for n in &named {
        sent.mark_named(n);
    }
    ((link || about && named.is_empty()) && sent.clean(&["two", "three"], &state_names))
        .then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    if !task.contains("JSON") || !(2..=3).contains(&doc.data.len()) {
        return None;
    }
    let tables: Vec<Table> = doc.data.iter().map(|b| table(b)).collect::<Option<_>>()?;
    let sheet = sheet(tables)?;
    let known = sheet.states();
    let names: Vec<&str> = known.iter().map(String::as_str).collect();
    let refs: Vec<&Table> = sheet.tables.iter().collect();
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &sheet, &known, rules),
        |sent, first| idle(sent, &names, &refs, first, &[]),
    )?;
    let (whole, reply_heads) = rules.form?;
    let (first, second) = rules.product?;
    let records = sheet.tables.get(sheet.records)?;
    // A factor outside the records must sit in a table the records point at.
    if first == second
        || [first, second]
            .iter()
            .any(|p| p.table != sheet.records && !sheet.linked(p.table))
    {
        return None;
    }
    // The group is a column of words in a linked table: the one the reply names,
    // or failing that the only one whose values repeat.
    let mut groups: Vec<Place> = Vec::new();
    for (_, t) in &sheet.links {
        let target = sheet.tables.get(*t)?;
        for col in 1..target.head.len() {
            if !target.is_number(col) {
                groups.push(Place { table: *t, col });
            }
        }
    }
    let head = |p: &Place| sheet.get(*p).and_then(|t| t.head.get(p.col));
    let asked: Vec<Place> = groups
        .iter()
        .filter(|p| head(p).is_some_and(|h| reply_heads.contains(h)))
        .copied()
        .collect();
    let repeats = |p: &&Place| {
        sheet.get(**p).is_some_and(|t| {
            t.cells(p.col)
                .enumerate()
                .any(|(i, a)| t.cells(p.col).skip(i + 1).any(|b| a == b))
        })
    };
    let group = match &asked[..] {
        [one] => *one,
        [] => {
            let mut loose = groups.iter().filter(repeats);
            let (one, None) = (loose.next()?, loose.next()) else {
                return None;
            };
            *one
        }
        _ => return None,
    };
    // The reply may name the group's column and nothing else from the tables.
    let group_head = head(&group)?;
    if reply_heads
        .iter()
        .any(|h| !same_word(h, group_head) && !rules.result.contains(h))
    {
        return None;
    }
    if [first, second].iter().any(|p| p.table == group.table) && group.table != sheet.records {
        // A table that prices the record cannot also name its group.
        return None;
    }
    let places = sheet.tables.get(group.table)?;
    // The state column is the one the keep and drop words are drawn from.
    let state = if rules.states.is_empty() {
        None
    } else {
        let mentions = |c: usize| {
            rules
                .states
                .iter()
                .all(|(w, _)| records.cells(c).any(|v| w.eq_ignore_ascii_case(v)))
        };
        let cols = sheet.state_cols();
        let mut cols = cols.iter().filter(|&&c| mentions(c));
        let (col, None) = (*cols.next()?, cols.next()) else {
            return None;
        };
        if [first, second].contains(&Place {
            table: sheet.records,
            col,
        }) {
            return None;
        }
        Some(col)
    };
    let keeps = rules.states.iter().any(|(_, counted)| *counted);
    let mut names: Vec<&str> = Vec::new();
    for place in places.cells(group.col) {
        if place.is_empty() {
            return None;
        }
        if !names.contains(&place) {
            names.push(place);
        }
    }
    let mut totals = vec![0i128; names.len()];
    let mut counted_any = false;
    for row in &records.rows {
        if let Some(col) = state {
            let value = cell(row, col).to_ascii_lowercase();
            let counted = match rules.states.iter().find(|(w, _)| *w == value) {
                Some((_, counted)) => *counted,
                // A state the rules never mention is only settled by "only"
                // or by a list of nothing but states to leave out.
                None if rules.only && keeps => false,
                None if !keeps => true,
                None => return None,
            };
            if !counted {
                continue;
            }
        }
        let linked = |t: usize| -> Option<&Vec<&str>> {
            let (col, _) = sheet.links.iter().find(|(_, target)| *target == t)?;
            let key = cell(row, *col);
            sheet
                .tables
                .get(t)?
                .rows
                .iter()
                .find(|r| r.first() == Some(&key))
        };
        let value = |p: Place| -> Option<i128> {
            if p.table == sheet.records {
                dec(cell(row, p.col))
            } else {
                dec(linked(p.table)?.get(p.col)?)
            }
        };
        counted_any = true;
        let amount = value(first)?.checked_mul(value(second)?)?;
        let name = linked(group.table)?.get(group.col)?;
        let slot = totals.get_mut(names.iter().position(|n| n == name)?)?;
        *slot = slot.checked_add(amount)?;
    }
    // Rules that leave no record at all were most likely misread.
    if !counted_any {
        return None;
    }
    let mut out = serde_json::Map::new();
    for (name, total) in names.iter().zip(totals) {
        if total == 0 {
            match rules.empty {
                Some(true) => {}
                Some(false) => continue,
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
