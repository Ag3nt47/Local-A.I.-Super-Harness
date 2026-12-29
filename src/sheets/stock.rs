//! Stock reconciliation: opening counts, a transaction log and a shelf count.

use super::exact::whole;
use super::lex::{each, idle, Sent};
use super::text::{group, set, Doc};

#[derive(Clone, Default)]
struct Rules {
    /// (code, +1 or -1)
    codes: Vec<(String, i128)>,
    /// (code, arrow, true when the item before the arrow is the one that loses)
    transfer: Option<(String, String, bool)>,
    object: bool,
    /// true for counted minus expected
    form: Option<bool>,
}

const ADDS: [&str; 10] = [
    "adds",
    "add",
    "puts",
    "put",
    "increases",
    "raises",
    "restores",
    "brings",
    "places",
    "returns",
];
const REMOVES: [&str; 11] = [
    "removes",
    "remove",
    "takes",
    "take",
    "subtracts",
    "deducts",
    "reduces",
    "decreases",
    "lowers",
    "cuts",
    "pulls",
];
const MOVES: [&str; 6] = [
    "moves",
    "shifts",
    "transfers",
    "switches",
    "carries",
    "reassigns",
];

/// Words of the sums themselves: a sentence with one of them that nobody
/// understood is a rule left unread.
const SUBJECT: [&str; 12] = [
    "units",
    "unit",
    "stock",
    "log",
    "item",
    "items",
    "adds",
    "removes",
    "expected",
    "difference",
    "quantity",
    "quantities",
];

/// Reads what each code named in a sentence does. A code's clause runs from
/// its name to the next code.
fn codes(sent: &mut Sent, rules: &mut Rules) -> Option<()> {
    let named: Vec<usize> = (0..sent.len())
        .filter(|&i| {
            let raw = sent.raw_word(i);
            raw.len() >= 2 && raw != "JSON" && raw.bytes().all(|b| b.is_ascii_uppercase())
        })
        .collect();
    if named.is_empty() {
        return None;
    }
    // "CODE x>y n": the letters stand for the two items and the amount.
    let shape = sent.take(re!(
        r"(?-u)\b([a-z]{2,15}) ([a-z])\s*(->|=>|>)\s*([a-z]) ([a-z])\b"
    ));
    // An aside in brackets says why a code exists; it may use a few plain
    // words that would matter elsewhere.
    if let Some(aside) = sent.spot(re!(r"(?-u)\([ -'*-~]*\)")) {
        for i in 0..sent.len() {
            let inside = (aside.from..aside.to).contains(&sent.at(i));
            if inside && matches!(sent.word(i), "when" | "where" | "one" | "two" | "other") {
                sent.mark_words(i, i + 1);
            }
        }
    }
    for (k, &at) in named.iter().enumerate() {
        let end = named.get(k + 1).copied().unwrap_or(sent.len());
        let code = sent.raw_word(at).to_string();
        sent.mark_words(at, at + 1);
        let within = |list: &[&str], sent: &Sent| -> Vec<usize> {
            sent.find(list)
                .into_iter()
                .filter(|i| (at..end).contains(i))
                .collect()
        };
        let (adds, removes, moves) = (
            within(&ADDS, sent),
            within(&REMOVES, sent),
            within(&MOVES, sent),
        );
        let verbs = [&adds[..], &removes[..], &moves[..]].concat();
        if let Some(shape) = shape.as_ref().filter(|s| sent.raw(s, 1) == code) {
            let (one, arrow, two, amount) = (
                sent.low(shape, 2).to_string(),
                sent.low(shape, 3).to_string(),
                sent.low(shape, 4).to_string(),
                sent.low(shape, 5).to_string(),
            );
            let balanced = adds.len() == 1 && removes.len() == 1 && moves.is_empty()
                || adds.is_empty() && removes.is_empty() && moves.len() == 1;
            if one == two || amount == one || amount == two || !balanced {
                return None;
            }
            // The losing item follows "from" or "out of"; the gaining one "to" or "into".
            let from = sent.take(re!(
                r"(?-u)\b(?:from|out of)(?: item| product| line)? ([a-z])\b"
            ))?;
            let to = sent.take(re!(
                r"(?-u)\b(?:to|into|in|onto)(?: item| product| line)? ([a-z])\b"
            ))?;
            let (loses, gains) = (sent.low(&from, 1).to_string(), sent.low(&to, 1).to_string());
            let forward = match (loses == one && gains == two, loses == two && gains == one) {
                (true, false) => true,
                (false, true) => false,
                _ => return None,
            };
            if !(at..end).contains(&sent.word_from(from.from))
                || !(at..end).contains(&sent.word_from(to.from))
            {
                return None;
            }
            for i in at..end {
                if sent.free(i) && sent.word(i) == amount {
                    sent.mark_words(i, i + 1);
                }
            }
            set(&mut rules.transfer, (code, arrow, forward))?;
        } else {
            let sign = match (&adds[..], &removes[..], &moves[..]) {
                ([_], [], []) => 1,
                ([], [_], []) => -1,
                _ => return None,
            };
            // A particle that pulls the other way makes the verb unclear.
            let against: &[&str] = if sign > 0 {
                &["out", "off", "away"]
            } else {
                &["in", "into", "back", "onto"]
            };
            if !within(against, sent).is_empty() || rules.codes.iter().any(|(c, _)| *c == code) {
                return None;
            }
            rules.codes.push((code, sign));
        }
        for i in verbs {
            sent.mark_words(i, i + 1);
        }
    }
    sent.clean(&[], &[]).then_some(())
}

fn read(sent: &mut Sent, label: &str, names: &[&str], rules: &mut Rules) -> Option<()> {
    if sent.ask {
        return None;
    }
    if sent.has(re!(r"(?-u)\bminus\b")) {
        // Which way the difference runs: the counted figure first, or second.
        let minus = sent.take(re!(r"(?-u)\bminus\b"))?;
        let at = sent.word_from(minus.from);
        let parts: Vec<&str> = label.split(' ').collect();
        let held = |first: usize, sent: &Sent| {
            parts
                .iter()
                .enumerate()
                .all(|(k, part)| sent.word(first + k) == *part)
        };
        // "the shelf count minus" or "the shelf figure minus".
        let filler = |i: usize| {
            matches!(
                sent.word(i),
                "figure" | "figures" | "count" | "number" | "quantity" | "total" | "value"
            )
        };
        let before = (0..=1).any(|skip| {
            at >= parts.len() + skip
                && held(at - parts.len() - skip, sent)
                && (at - skip..at).all(filler)
        });
        let after = (1..=3).any(|skip| {
            held(at + skip, sent)
                && (1..skip).all(|k| matches!(sent.word(at + k), "the" | "its" | "that" | "your"))
        });
        if before == after {
            return None;
        }
        for i in 0..sent.len() {
            if held(i, sent) {
                sent.mark_words(i, i + parts.len());
            }
        }
        sent.take(re!(
            r"(?-u)\b(?:differs?|different|disagrees?|do(?:es)? not (?:match|agree)|don't (?:match|agree)|doesn't (?:match|agree)|mismatch(?:es|ed)?|(?:is|are) (?:off|out)|not equal|unequal)\b"
        ))?;
        if sent.take(re!(r"(?-u)\bjson object\b")).is_some() {
            rules.object = true;
        }
        const ALLOW: [&str; 10] = [
            "only", "just", "nothing", "else", "other", "count", "counts", "should", "where",
            "when",
        ];
        if !sent.clean(&ALLOW, names) {
            return None;
        }
        return set(&mut rules.form, before);
    }
    if sent.replies() && sent.take(re!(r"(?-u)\bjson object\b")).is_some() {
        rules.object = true;
        sent.bare();
        return sent
            .clean(
                &["only", "just", "nothing", "else", "other", "where"],
                names,
            )
            .then_some(());
    }
    if codes(sent, rules).is_some() {
        return Some(());
    }
    None
}

/// The steps in words: start from the opening figures, run the log, compare.
fn plan(sent: &mut Sent, labels: [&str; 3], names: &[&str]) -> bool {
    let known = labels
        .iter()
        .filter(|l| {
            let first = l.split(' ').next().unwrap_or("");
            (0..sent.len()).any(|i| super::text::same_word(sent.word(i), first))
        })
        .count();
    const ALLOW: [&str; 14] = [
        "then", "top", "bottom", "first", "last", "against", "count", "counts", "counted", "once",
        "after", "before", "next", "up",
    ];
    // One label will do when the sentence is plainly a step: "then compare
    // with the shelf count".
    let step = sent.has(re!(
        r"(?-u)^(?:then |next |finally |after that,? |lastly )?(?:compare|check|apply|replay|run|work through|go through|process|start|begin)\b"
    ));
    // "From bottom to top" would run the log the other way.
    let backwards = sent.has(re!(
        r"(?-u)\bfrom (?:the )?(?:bottom|last|end)\b|\b(?:bottom|last)(?: \w+)? (?:to|up to) (?:the )?(?:top|first)\b|\bbottom[- ]up\b|\bupwards\b|\bin reverse\b"
    ));
    (known >= 2 || known == 1 && step)
        && !backwards
        && !sent.ask
        && sent.find(&["reverse", "backwards", "undo"]).is_empty()
        && sent.clean(&ALLOW, names)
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
    if !task.contains("JSON object") || !task.contains('=') {
        return None;
    }
    let (open_label, mut stock) = counts(opening)?;
    let (count_label, shelf) = counts(counted)?;
    let (log_label, lines) = log.split_first()?;
    let log_label = log_label.strip_suffix(':')?.to_ascii_lowercase();
    if lines.is_empty() || lines.len() > 200 || count_label == open_label {
        return None;
    }
    let mut rules = Rules::default();
    let names: Vec<&str> = stock.iter().map(|(n, _)| *n).collect();
    let labels = [
        open_label.as_str(),
        log_label.as_str(),
        count_label.as_str(),
    ];
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| {
            read(&mut Sent::new_like(sent), &count_label, &names, rules)
                .or_else(|| plan(sent, labels, &names).then_some(()))
        },
        |sent, first| idle(sent, &names, &[], first, &SUBJECT),
    )?;
    let forward = rules.form?;
    if !rules.object {
        return None;
    }
    // Both lists must cover the same items, or the comparison is not defined.
    if shelf.len() != stock.len() || !stock.iter().all(|(n, _)| shelf.iter().any(|(s, _)| s == n)) {
        return None;
    }
    for line in lines {
        let c = re!(r"(?-u)^([A-Z]{2,15}) ([\w-]+?)(?:\s*(->|=>|>)\s*([\w-]+))? (\d+)$")
            .captures(line)?;
        let (word, amount) = (group(&c, 1), whole(group(&c, 5))?);
        let first = stock.iter().position(|(n, _)| *n == group(&c, 2))?;
        let mut change = |at: usize, by: i128| -> Option<()> {
            let slot = stock.get_mut(at)?;
            slot.1 = slot.1.checked_add(by)?;
            // Stock below nothing means the log and the counts disagree.
            (slot.1 >= 0).then_some(())
        };
        match c.get(4) {
            Some(other) => {
                let (code, arrow, forward) = rules.transfer.as_ref()?;
                if code != word || arrow != group(&c, 3) {
                    return None;
                }
                let second = (0..names.len()).find(|&i| names.get(i) == Some(&other.as_str()))?;
                if second == first {
                    return None;
                }
                let (from, to) = if *forward {
                    (first, second)
                } else {
                    (second, first)
                };
                change(from, -amount)?;
                change(to, amount)?;
            }
            None => {
                let (_, sign) = rules.codes.iter().find(|(k, _)| k == word)?;
                change(first, sign * amount)?;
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
