//! Merging rows of a sign-up sheet that match on a normalised field.

use super::exact::whole;
use super::text::{group, intro, reply, same_word, set, table, Doc};

#[derive(Clone, Copy, PartialEq)]
enum Fold {
    Case,
    Digits,
}

#[derive(Default)]
struct Rules {
    person: Option<String>,
    fields: Vec<(String, Fold)>,
    blank: Vec<String>,
    unused: Vec<String>,
    chain: bool,
    /// (lowest wanted, number column, person word, ascending)
    form: Option<(bool, String, String, bool)>,
}

fn field(clause: &str) -> Option<(String, Fold)> {
    if let Some(c) = re!(
        r"(?i-u)^their (\w+?)(?: addresse?)?s? are (?:identical|the same|equal)(?:,? ignoring (?:letter )?case| (?:once|when|after|if) (?:upper and lower case (?:are|is) ignored|(?:letter )?case is ignored|capitali[sz]ation is ignored))$"
    )
    .captures(clause)
    {
        return Some((group(&c, 1).into(), Fold::Case));
    }
    let c = re!(
        r"(?i-u)^their (\w+?)(?: number)?s? (?:contain|have|hold) the same digits (?:once|when|after) (?:every|all|each) non-digit characters? (?:is|are|has been|have been) (?:removed|stripped|dropped)$"
    )
    .captures(clause)?;
    Some((group(&c, 1).into(), Fold::Digits))
}

fn read(text: &str, rules: &mut Rules) -> Option<()> {
    if let Some(rest) = reply(text) {
        let c = re!(
            r"(?i-u)^a json (?:array|list) (?:holding|of|containing|with) the (lowest|smallest|first|highest|largest|last) (\w+) numbers? (?:of|for|from) each (\w+),? (?:in (ascending|increasing|descending|decreasing) order|sorted (ascending|descending)|from (lowest|highest) to (?:highest|lowest))$"
        )
        .captures(rest)?;
        let low = matches!(
            group(&c, 1).to_ascii_lowercase().as_str(),
            "lowest" | "smallest" | "first"
        );
        let way = [4, 5, 6]
            .iter()
            .map(|&i| group(&c, i))
            .find(|w| !w.is_empty())?
            .to_ascii_lowercase();
        let up = matches!(way.as_str(), "ascending" | "increasing" | "lowest");
        return set(
            &mut rules.form,
            (low, group(&c, 2).into(), group(&c, 3).into(), up),
        );
    }
    if let Some(c) = re!(r"(?i-u)^two rows are the same (\w+) if ([ -~]+)$").captures(text) {
        for clause in re!(r"(?i-u),? or (?:if )?").split(group(&c, 2)) {
            rules.fields.push(field(clause.trim())?);
        }
        return set(&mut rules.person, group(&c, 1).into());
    }
    if let Some(c) = re!(
        r"(?i-u)^an? (?:blank|empty|missing) (\w+)(?: number| address)? (?:matches|equals) nothing$"
    )
    .captures(text)
    {
        rules.blank.push(group(&c, 1).into());
        return Some(());
    }
    if let Some(c) =
        re!(r"(?i-u)^(\w+) (?:play no part|are ignored|do not matter|don't matter|are irrelevant)$")
            .captures(text)
    {
        rules.unused.push(group(&c, 1).into());
        return Some(());
    }
    let c = re!(
        r"(?i-u)^matches chain(?::|,)? if row a matches row b and row b matches row c,? (?:then )?all three are (?:one|the same) (\w+)$"
    )
    .captures(text)?;
    rules.chain = !rules.chain
        && rules
            .person
            .as_ref()
            .is_none_or(|p| same_word(p, group(&c, 1)));
    rules.chain.then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("JSON") || !task.contains("same ") || !task.contains(" rows ") {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if sentence.ask {
            return None;
        }
        if read(&sentence.text, &mut rules).is_none() && !(i == 0 && intro(sentence, &[])) {
            return None;
        }
    }
    let person = rules.person?;
    let (low, number_word, who, up) = rules.form?;
    if !same_word(&who, &person) || rules.fields.is_empty() || table.rows.len() > 100 {
        return None;
    }
    let number = table.col(&number_word)?;
    let numbers: Vec<i128> = table.cells(number).map(whole).collect::<Option<_>>()?;
    if numbers
        .iter()
        .enumerate()
        .any(|(i, n)| numbers.iter().skip(i + 1).any(|o| o == n))
    {
        return None;
    }
    let mut keys: Vec<Vec<Option<String>>> = Vec::new();
    let mut used = vec![number];
    for (word, fold) in &rules.fields {
        let col = table.col(word)?;
        if used.contains(&col) {
            return None;
        }
        used.push(col);
        let may_be_blank = rules.blank.iter().any(|b| table.col(b) == Some(col));
        let mut column = Vec::new();
        for cell in table.cells(col) {
            let folded = match fold {
                Fold::Case => cell.to_ascii_lowercase(),
                Fold::Digits => cell.chars().filter(char::is_ascii_digit).collect(),
            };
            // A blank needs its stated rule; text with no digits at all has none.
            if folded.is_empty() && !(cell.is_empty() && may_be_blank) {
                return None;
            }
            column.push((!folded.is_empty()).then_some(folded));
        }
        keys.push(column);
    }
    // Every "plays no part" and "blank" remark must point at a real column.
    if rules
        .unused
        .iter()
        .any(|w| table.col(w).is_none_or(|c| used.contains(&c)))
        || rules.blank.iter().any(|w| {
            table
                .col(w)
                .is_none_or(|c| !used.contains(&c) || c == number)
        })
    {
        return None;
    }
    let size = table.rows.len();
    let matches = |a: usize, b: usize| {
        keys.iter().any(|column| matches!((column.get(a), column.get(b)), (Some(Some(x)), Some(Some(y))) if x == y))
    };
    let mut owner: Vec<usize> = (0..size).collect();
    for a in 0..size {
        for b in a + 1..size {
            if matches(a, b) {
                let (keep, lose) = (owner.get(a).copied()?, owner.get(b).copied()?);
                if keep != lose {
                    owner
                        .iter_mut()
                        .filter(|o| **o == lose)
                        .for_each(|o| *o = keep);
                }
            }
        }
    }
    if !rules.chain {
        // Without the chaining rule the groups are only clear if every pair inside matches.
        for a in 0..size {
            for b in a + 1..size {
                if owner.get(a) == owner.get(b) && !matches(a, b) {
                    return None;
                }
            }
        }
    }
    let mut picks: Vec<i128> = Vec::new();
    for group in 0..size {
        let members = (0..size)
            .filter(|&i| owner.get(i) == Some(&group))
            .filter_map(|i| numbers.get(i).copied());
        let pick = if low { members.min() } else { members.max() };
        picks.extend(pick);
    }
    picks.sort_unstable();
    if !up {
        picks.reverse();
    }
    let picks: Vec<i64> = picks
        .into_iter()
        .map(i64::try_from)
        .collect::<Result<_, _>>()
        .ok()?;
    serde_json::to_string(&picks).ok()
}
