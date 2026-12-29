//! Stock reconciliation: opening counts, a transaction log and a shelf count.

use super::exact::whole;
use super::text::{group, idle, intro, reply, same_word, set, Doc};

#[derive(Default)]
struct Rules {
    /// (opening label, log label, counted label)
    plan: Option<(String, String, String)>,
    /// (code, +1 or -1)
    codes: Vec<(String, i128)>,
    transfer: Option<String>,
    /// (counted label, counted minus expected)
    form: Option<(String, bool)>,
}

fn code(clause: &str, rules: &mut Rules) -> Option<()> {
    if let Some(c) = re!(
        r"(?-u)^([A-Z]{2,12}) (adds|puts|removes|subtracts|deducts|takes off|takes away|takes)(?: units| them| stock| items)?(?: back| again| off| away| out)?$"
    )
    .captures(clause)
    {
        let sign = if matches!(group(&c, 2), "adds" | "puts") { 1 } else { -1 };
        if rules.codes.iter().any(|(k, _)| k == group(&c, 1)) {
            return None;
        }
        rules.codes.push((group(&c, 1).into(), sign));
        return Some(());
    }
    let c = re!(
        r"(?-u)^([A-Z]{2,12}) x>y n (?:takes n units (?:out of|from) item x and puts them (?:into|in) item y|moves n units from item x (?:to|into) item y)(?: \(([ -'*-~]*)\))?$"
    )
    .captures(clause)?;
    // An aside in brackets may explain the code but not add to it.
    if let Some(aside) = c.get(2) {
        let aside = aside.as_str();
        let told = ["used when ", "used for ", "used if ", "for when "]
            .iter()
            .find_map(|p| aside.strip_prefix(p));
        if !idle(told?, &[]) {
            return None;
        }
    }
    set(&mut rules.transfer, group(&c, 1).into())
}

fn read(text: &str, rules: &mut Rules) -> Option<()> {
    if let Some(rest) = reply(text) {
        let c = re!(
            r"(?i-u)^a json object (?:containing|holding|with|listing) (?:just|only) the items whose ([a-z ]+?) differs from the expected (?:count|value|figure|one),? each mapped to (?:the |its )?([a-z ]+?) minus (?:the |its )?([a-z ]+)$"
        )
        .captures(rest)?;
        let (label, a, b) = (group(&c, 1), group(&c, 2), group(&c, 3));
        let expected = |s: &str| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "expected" | "expected count" | "expected value"
            )
        };
        let forward = if a.eq_ignore_ascii_case(label) && expected(b) {
            true
        } else if b.eq_ignore_ascii_case(label) && expected(a) {
            false
        } else {
            return None;
        };
        return set(&mut rules.form, (label.to_ascii_lowercase(), forward));
    }
    if let Some(c) = re!(
        r"(?i-u)^start (?:from|with) the (\w+) counts?,? (?:then )?apply the (\w+) (?:from top to bottom|in order|top to bottom|line by line|from first to last),? (?:and )?then compare the result (?:with|to|against) the ([a-z ]+)$"
    )
    .captures(text)
    {
        let found = (group(&c, 1).to_ascii_lowercase(), group(&c, 2).to_ascii_lowercase(), group(&c, 3).to_ascii_lowercase());
        return set(&mut rules.plan, found);
    }
    let mut trial = Rules::default();
    trial.codes.clone_from(&rules.codes);
    trial.transfer.clone_from(&rules.transfer);
    for clause in re!(r"(?-u),\s*(?:and\s+)?").split(text) {
        code(clause.trim(), &mut trial)?;
    }
    rules.codes = trial.codes;
    rules.transfer = trial.transfer;
    Some(())
}

/// "Label: a=1, b=2" as the label and its counts.
fn counts<'a>(block: &[&'a str]) -> Option<(String, Vec<(&'a str, i128)>)> {
    let [line] = block else { return None };
    let (label, items) = line.split_once(": ")?;
    let mut out: Vec<(&str, i128)> = Vec::new();
    for item in items.split(',') {
        let (name, value) = item.trim().split_once('=')?;
        let name = name.trim();
        let plain = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !plain || out.iter().any(|(n, _)| *n == name) {
            return None;
        }
        out.push((name, whole(value.trim())?));
    }
    (!out.is_empty() && out.len() <= 50).then_some((label.trim().to_ascii_lowercase(), out))
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [opening, log, counted] = &doc.data[..] else {
        return None;
    };
    if !task.contains("JSON object") || !task.contains('=') || !task.contains("ompare") {
        return None;
    }
    let (open_label, mut stock) = counts(opening)?;
    let (count_label, shelf) = counts(counted)?;
    let (log_label, lines) = log.split_first()?;
    let log_label = log_label.strip_suffix(':')?.to_ascii_lowercase();
    if lines.is_empty() || lines.len() > 200 {
        return None;
    }
    let mut rules = Rules::default();
    let names: Vec<&str> = stock.iter().map(|(n, _)| *n).collect();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if sentence.ask {
            return None;
        }
        if read(&sentence.text, &mut rules).is_none() && !(i == 0 && intro(sentence, &names)) {
            return None;
        }
    }
    let (start, applied, compared) = rules.plan?;
    let (label, forward) = rules.form?;
    if !same_word(&start, &open_label)
        || applied != log_label
        || compared != count_label
        || label != count_label
    {
        return None;
    }
    // Both lists must cover the same items, or the comparison is not defined.
    if shelf.len() != stock.len() || !stock.iter().all(|(n, _)| shelf.iter().any(|(s, _)| s == n)) {
        return None;
    }
    for line in lines {
        let c = re!(r"(?-u)^([A-Z]{2,12}) ([\w-]+)(?:>([\w-]+))? (\d+)$").captures(line)?;
        let (word, amount) = (group(&c, 1), whole(group(&c, 4))?);
        let from = stock.iter().position(|(n, _)| *n == group(&c, 2))?;
        let mut change = |at: usize, by: i128| -> Option<()> {
            let slot = stock.get_mut(at)?;
            slot.1 = slot.1.checked_add(by)?;
            // Stock below nothing means the log and the counts disagree.
            (slot.1 >= 0).then_some(())
        };
        match c.get(3) {
            Some(to) => {
                if rules.transfer.as_deref() != Some(word) {
                    return None;
                }
                let to = (0..names.len()).find(|&i| names.get(i) == Some(&to.as_str()))?;
                if to == from {
                    return None;
                }
                change(from, -amount)?;
                change(to, amount)?;
            }
            None => {
                let (_, sign) = rules.codes.iter().find(|(k, _)| k == word)?;
                change(from, sign * amount)?;
            }
        }
    }
    let mut out = serde_json::Map::new();
    for (name, expected) in &stock {
        let (_, seen) = shelf.iter().find(|(s, _)| s == name)?;
        let gap = if forward {
            seen - expected
        } else {
            expected - seen
        };
        if gap != 0 {
            out.insert(
                (*name).to_string(),
                serde_json::Value::from(i64::try_from(gap).ok()?),
            );
        }
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
