//! Filtering a table by stated conditions and ranking what is left.

use super::exact::{count, dec};
use super::filter::{clauses, condition, subject, Test};
use super::text::{cell, group, intro, reply, set, table, taken, Doc, Table};
use std::cmp::Ordering;

#[derive(Clone, Copy)]
struct Key {
    col: usize,
    down: bool,
    text: bool,
}

#[derive(Default)]
struct Rules {
    tests: Option<Vec<Test>>,
    first: Option<Key>,
    ties: Option<Vec<Key>>,
    /// (how many, column to list)
    form: Option<(usize, usize)>,
}

const JOINING: [&str; 13] = [
    "by", "in", "order", "the", "number", "of", "total", "a", "their", "its", "with", "on", "count",
];

/// One sort key: a column and a direction, with every word accounted for.
fn key(text: &str, table: &Table) -> Option<Key> {
    let lower = text.to_ascii_lowercase();
    let forms = [
        (
            re!(r"(?-u)\b(?:most|highest|largest|greatest|biggest|best) first\b"),
            true,
            false,
        ),
        (
            re!(r"(?-u)\b(?:least|fewest|lowest|smallest|worst) first\b"),
            false,
            false,
        ),
        (
            re!(
                r"(?-u)\bin descending order\b|\bdescending\b|\bfrom (?:most|highest|largest) to (?:least|fewest|lowest|smallest)\b|\bhigh to low\b"
            ),
            true,
            false,
        ),
        (
            re!(
                r"(?-u)\bin ascending order\b|\bascending\b|\bfrom (?:least|fewest|lowest|smallest) to (?:most|highest|largest)\b|\blow to high\b"
            ),
            false,
            false,
        ),
        (
            re!(r"(?-u)\bz to a\b|\b(?:in )?reverse alphabetical(?: order)?\b"),
            true,
            true,
        ),
        (
            re!(r"(?-u)\ba to z\b|\balphabetically\b|\b(?:in )?alphabetical(?: order)?\b"),
            false,
            true,
        ),
        (
            re!(r"(?-u)\b(?:higher|more|greater|larger|bigger|better|most|highest|largest)\b"),
            true,
            false,
        ),
        (
            re!(r"(?-u)\b(?:lower|fewer|less|smaller|fewest|lowest|least|smallest)\b"),
            false,
            false,
        ),
    ];
    let (found, down, text) = forms
        .iter()
        .find_map(|(p, down, text)| Some((p.find(&lower)?, *down, *text)))?;
    let rest = format!(
        "{} {}",
        lower.get(..found.start()).unwrap_or(""),
        lower.get(found.end()..).unwrap_or("")
    );
    if forms.iter().any(|(p, _, _)| p.is_match(&rest)) || rest.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    const BARRED: [&str; 8] = [
        "or", "and", "if", "unless", "except", "then", "first", "last",
    ];
    let (col, denied) = subject(&rest, table, &JOINING, &BARRED)?;
    // Words order text; sizes order numbers. A mismatch is not a key we know.
    let numeric = table.is_number(col);
    (!denied && numeric != text && !table.is_flag(col)).then_some(Key { col, down, text })
}

fn read(text: &str, table: &Table, rules: &mut Rules) -> Option<()> {
    if let Some(rest) = reply(text) {
        let c = re!(
            r"(?i-u)^a json (?:array|list) (?:of|with|holding|containing) the (?:top|first|best) (\w+) (\w+?)(?:,? in (?:rank|ranked|ranking|that) order|,? in order(?: of rank)?|,? best first)?$"
        )
        .captures(rest)
        .or_else(|| {
            re!(
                r"(?i-u)^a json (?:array|list) (?:of|with|holding|containing) the (\w+) of the (?:top|first|best) (\w+)(?:,? in (?:rank|ranked|ranking|that) order|,? in order(?: of rank)?|,? best first)?$"
            )
            .captures(rest)
        })?;
        let (a, b) = (group(&c, 1), group(&c, 2));
        let (many, what) = match count(a) {
            Some(n) => (n, b),
            None => (count(b)?, a),
        };
        let col = table.col(what)?;
        if table.is_number(col) || !(1..=50).contains(&many) {
            return None;
        }
        return set(&mut rules.form, (many as usize, col));
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:keep|shortlist|consider|include|use|retain) only (?:the |those )?\w+ (?:who|that|which|with) ([ -~]+)$"
    )
    .captures(text)
    .or_else(|| {
        re!(
            r"(?i-u)^only (?:the |those )?\w+ (?:who|that|which|with) ([ -~]+?) (?:qualify|are eligible|are considered|stay in|remain|make the shortlist)$"
        )
        .captures(text)
    })
    .or_else(|| {
        re!(r"(?i-u)^an? \w+ qualifies only (?:with|if (?:it|they|he or she) (?:has|have)) ([ -~]+)$").captures(text)
    }) {
        let tests: Option<Vec<Test>> = clauses(group(&c, 1)).into_iter().map(|p| condition(p, table)).collect();
        return set(&mut rules.tests, tests?);
    }
    if let Some(c) = re!(
        r"(?i-u)^(?:rank|sort|order) (?:the ones that remain|the ones left|those that remain|those left|the rest|(?:the )?(?:remaining|qualifying|eligible|surviving|shortlisted) \w+|those (?:who|that) (?:qualify|remain|are left)|the \w+ that remain|the \w+ who remain|the survivors|them|what remains|whoever remains|whoever is left) (?:by|on) ([ -~]+)$"
    )
    .captures(text)
    {
        return set(&mut rules.first, key(group(&c, 1), table)?);
    }
    if let Some(c) = re!(r"(?i-u)^(?:(?:break|resolve|settle|split) (?:any |remaining |all )?ties|ties are (?:broken|settled|resolved|split)|ties go) (?:by|with|using|on|to) ([ -~]+)$")
        .captures(text)
    {
        let keys: Option<Vec<Key>> = re!(r"(?i-u)(?:,\s*|\s+)(?:and\s+)?then\s+(?:by\s+|on\s+|to\s+)?")
            .split(group(&c, 1))
            .map(|k| key(k, table))
            .collect();
        return set(&mut rules.ties, keys?);
    }
    None
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("JSON") || !task.contains(" by ") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if sentence.ask {
            return None;
        }
        if read(&sentence.text, &table, &mut rules).is_none()
            && !(i == 0 && intro(sentence, &taken(&[&table])))
        {
            return None;
        }
    }
    let (many, out) = rules.form?;
    let mut keys = vec![rules.first?];
    keys.extend(rules.ties.unwrap_or_default());
    let tests = rules.tests.unwrap_or_default();
    let mut kept: Vec<&Vec<&str>> = Vec::new();
    for row in &table.rows {
        let mut pass = true;
        for test in &tests {
            pass &= test.holds(row)?;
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
    if kept.len() < many {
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
