//! Filtering a table by stated conditions and ranking what is left.

use super::exact::{count, dec};
use super::filter::{filter, Filter};
use super::lex::{each, idle, Hit, Named, Sent};
use super::text::{cell, set, table, Doc, Table};
use std::cmp::Ordering;

#[derive(Clone, Copy)]
struct Key {
    col: usize,
    down: bool,
    text: bool,
}

#[derive(Clone, Default)]
struct Rules {
    filters: Vec<Filter>,
    first: Vec<Key>,
    ties: Vec<Key>,
    /// Columns a tie rule speaks of as already level.
    level: Vec<usize>,
    /// (how many, when a number is given; column to list)
    form: Option<(Option<usize>, usize)>,
    /// How many are wanted, when a sentence other than the reply says so.
    wanted: Option<usize>,
}

/// Takes every word that gives a direction: (place, downwards, for text).
fn directions(sent: &mut Sent) -> Vec<(usize, bool, bool)> {
    let forms = [
        (
            re!(r"(?-u)\bz to a\b|\breverse[ -]alphabetical(?:ly)?(?: order)?\b"),
            true,
            true,
        ),
        (
            re!(r"(?-u)\ba to z\b|\balphabetical(?:ly)?(?: order)?\b"),
            false,
            true,
        ),
        (
            re!(
                r"(?-u)\b(?:most|highest|largest|greatest|biggest|best|top) first\b|\bdescending(?: order)?\b|\bhigh(?:est)? to low(?:est)?\b|\bmost to (?:least|fewest)\b|\blargest to smallest\b"
            ),
            true,
            false,
        ),
        (
            re!(
                r"(?-u)\b(?:least|fewest|lowest|smallest|worst) first\b|\bascending(?: order)?\b|\blow(?:est)? to high(?:est)?\b|\b(?:least|fewest) to most\b|\bsmallest to largest\b"
            ),
            false,
            false,
        ),
        (
            re!(
                r"(?-u)\b(?:higher|more|greater|larger|bigger|better|most|highest|largest|greatest|biggest|best)\b"
            ),
            true,
            false,
        ),
        (
            re!(r"(?-u)\b(?:lower|fewer|less|smaller|fewest|lowest|least|smallest)\b"),
            false,
            false,
        ),
    ];
    let mut out = Vec::new();
    for (pattern, down, text) in forms {
        for hit in sent.takes(pattern) {
            out.push((hit.from, down, text));
        }
    }
    out.sort_by_key(|d| d.0);
    out
}

/// Reads sort keys: each named column with the direction word that goes with it.
fn keys(sent: &mut Sent, table: &Table, rules: &mut Rules) -> Option<()> {
    // "Comes last" would turn a key round; that is not read here.
    if sent.has(re!(
        r"(?-u)\b(?:comes?|goes?|ranks?|ranked|placed|listed|put) (?:last|behind|lower|later|below|after)\b"
    )) {
        return None;
    }
    sent.takes(re!(
        r"(?-u)\b(?:comes?|goes?|is placed|placed|ranks?|is ranked|ranked|is listed|listed|is put|put) (?:first|ahead|higher|earlier|above)\b|\b(?:wins?|takes? priority|takes? precedence|is preferred|ahead)\b"
    ));
    let tie: Vec<Hit> = sent.takes(re!(
        r"(?-u)\bties?\b|\btied\b|\btie-?break\w*|\blevel\b|\bequal\b|\bdraws?\b|\b(?:the )?same\b|\bidentical\b|\bstill\b"
    ));
    let cues = directions(sent);
    let cols: Vec<Named> = sent.columns(table);
    if cues.is_empty() || cols.is_empty() {
        return None;
    }
    sent.takes(re!(r"(?-u)\b(?:rank|ranked|ranking|sort|sorted|sorting)\b"));
    // A column said to be level is a condition, not a key.
    let conditional = |n: &Named| {
        tie.iter().any(|t| {
            let after = sent.word_from(t.from);
            let next = sent.word_from(t.to);
            // "level on shifts", "ties on shifts"
            let onto = matches!(sent.word(next), "on" | "in" | "for" | "at") && next + 1 == n.first;
            (after >= n.end && after <= n.end + 2) || next == n.first || onto
        })
    };
    // The first column can also be the word for a row, as in "order the runners";
    // it is a key only beside a direction for text.
    let noun = |n: &Named| {
        n.col == 0
            && !cues.iter().any(|(place, _, text)| {
                let at = sent.word_from(*place);
                *text && at + 4 >= n.first && at <= n.end + 3
            })
    };
    let spare = cues.len() < cols.len();
    let (level, sorted): (Vec<Named>, Vec<Named>) = cols
        .iter()
        .filter(|n| !(spare && noun(n)))
        .partition(|n| conditional(n));
    if sorted.len() != cues.len() {
        return None;
    }
    let mut found = Vec::new();
    for (k, (named, (place, down, text))) in sorted.iter().zip(&cues).enumerate() {
        // Each direction sits between the keys before and after its own.
        let from = if k == 0 {
            0
        } else {
            sent.at(sorted.get(k - 1)?.end.saturating_sub(1))
        };
        let to = sorted
            .get(k + 1)
            .map_or(sent.text().len(), |n| sent.at(n.first));
        let numeric = table.is_number(named.col);
        if !(from..to).contains(place)
            || numeric == *text
            || table.is_flag(named.col)
            || numeric && !sent.plainly(named)
        {
            return None;
        }
        found.push(Key {
            col: named.col,
            down: *down,
            text: *text,
        });
    }
    for named in &cols {
        sent.mark_named(named);
    }
    // "Last by name" opens a final tie-break; "most last" would turn a key round.
    for hit in sent.takes(re!(
        r"(?-u)\b(?:last|lastly|finally)(?: of all)?,? (?:by|to|on)\b|\blast of all\b"
    )) {
        if sorted
            .iter()
            .filter(|n| sent.at(n.first) > hit.from)
            .count()
            > 1
        {
            return None;
        }
    }
    // "First by" likewise opens the list of keys.
    if let Some(hit) = sent.take(re!(r"(?-u)\bfirst by\b")) {
        if sorted.iter().any(|n| sent.at(n.first) < hit.from) {
            return None;
        }
    }
    const ALLOW: [&str; 8] = [
        "if", "where", "when", "whenever", "once", "next", "after", "two",
    ];
    if !sent.clean(&ALLOW, &[]) {
        return None;
    }
    rules.level.extend(level.iter().map(|n| n.col));
    // "And finally by name": said after the first key, it is one more tie-break.
    // With a verb of its own ("then rank the rest by...") it is the first key.
    let verb = sent.has(re!(r"(?-u)\b(?:rank|sort|order|arrange|list)\b"));
    let carries_on = !verb
        && matches!(
            sent.word(0),
            "and" | "then" | "finally" | "lastly" | "next" | "after"
        );
    if tie.is_empty() && !carries_on {
        if !rules.first.is_empty() {
            return None;
        }
        rules.first = found;
    } else {
        rules.ties.extend(found);
    }
    Some(())
}

/// "We need the three best couriers": how many are wanted, said outside the
/// reply sentence. No column but the row's own may be named.
fn wanted(sent: &mut Sent, table: &Table) -> Option<usize> {
    let hit = sent.take(re!(
        r"(?-u)\b(?:top|best|first|leading) (\w+)\b|\b(\w+) (?:best|top|strongest|finest|leading|highest-ranked|top-ranked|highest ranked)\b"
    ))?;
    let word = [1, 2]
        .into_iter()
        .map(|g| sent.low(&hit, g))
        .find(|w| !w.is_empty())?;
    let n = count(word).filter(|n| (1..=50).contains(n))?;
    let cols = sent.columns(table);
    if cols.iter().any(|c| c.col != 0) {
        return None;
    }
    sent.clean(&[], &[]).then_some(n as usize)
}

fn read(sent: &mut Sent, table: &Table, rules: &mut Rules) -> Option<()> {
    if sent.ask {
        return None;
    }
    if sent.replies() && sent.has(re!(r"(?-u)\bjson\b")) {
        sent.take(re!(r"(?-u)\bjson (?:array|list)\b"))?;
        sent.bare();
        let many = match sent.take(re!(r"(?-u)\b(?:top|first|best|leading)[ -](\w+)\b")) {
            Some(hit) => {
                let n = count(sent.low(&hit, 1)).filter(|n| (1..=50).contains(n))?;
                Some(n as usize)
            }
            None => None,
        };
        let cols: Vec<Named> = sent.columns(table);
        let wordy = |c: usize| !table.is_number(c) && !table.is_flag(c);
        let col = match &cols[..] {
            [named] if wordy(named.col) => named.col,
            [] => {
                let mut texts = (0..table.head.len()).filter(|&c| wordy(c));
                let (one, None) = (texts.next()?, texts.next()) else {
                    return None;
                };
                one
            }
            _ => return None,
        };
        for named in &cols {
            sent.mark_named(named);
        }
        const ALLOW: [&str; 11] = [
            "only", "just", "nothing", "else", "rank", "ranked", "ranking", "sorted", "best",
            "other", "first",
        ];
        if !sent.clean(&ALLOW, &[]) {
            return None;
        }
        return set(&mut rules.form, (many, col));
    }
    if let Some(n) = wanted(&mut Sent::new_like(sent), table) {
        return set(&mut rules.wanted, n);
    }
    if !sent.text().bytes().any(|b| b.is_ascii_digit())
        && keys(&mut Sent::new_like(sent), table, rules).is_some()
    {
        return Some(());
    }
    rules.filters.push(filter(sent, table)?);
    Some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("JSON") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &table, rules),
        |sent, first| idle(sent, &[], &[&table], first, &["best", "top"]),
    )?;
    let (many, out) = rules.form?;
    // Said twice, the number wanted must be the same both times.
    let many = match (many, rules.wanted) {
        (Some(a), Some(b)) if a != b => return None,
        (a, b) => a.or(b),
    };
    let mut keys = rules.first;
    if keys.is_empty() {
        return None;
    }
    keys.extend(rules.ties);
    // A column called level must be one the rows were already sorted on.
    if rules
        .level
        .iter()
        .any(|c| !keys.iter().any(|k| k.col == *c))
    {
        return None;
    }
    let mut kept: Vec<&Vec<&str>> = Vec::new();
    for row in &table.rows {
        let mut pass = true;
        for filter in &rules.filters {
            pass &= filter.keeps(row)?;
        }
        if pass {
            kept.push(row);
        }
    }
    let order = |a: &Vec<&str>, b: &Vec<&str>| -> Ordering {
        for k in &keys {
            let (x, y) = (cell(a, k.col), cell(b, k.col));
            let way = if k.text {
                x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase())
            } else {
                dec(x).cmp(&dec(y))
            };
            let way = if k.down { way.reverse() } else { way };
            if way != Ordering::Equal {
                return way;
            }
        }
        Ordering::Equal
    };
    kept.sort_by(|a, b| order(a, b));
    let many = many.unwrap_or(kept.len());
    if kept.len() < many || many == 0 {
        return None;
    }
    // A full tie inside the listed part, or across its edge, leaves the list open.
    for pair in kept.windows(2).take(many) {
        if let [a, b] = pair {
            if order(a, b) == Ordering::Equal {
                return None;
            }
        }
    }
    let names: Vec<&str> = kept.iter().take(many).map(|r| cell(r, out)).collect();
    if names.iter().any(|n| n.is_empty()) {
        return None;
    }
    serde_json::to_string(&names).ok()
}
