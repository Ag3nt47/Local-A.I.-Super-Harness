//! Shared costs settled into each person's net position.

use super::{cents_number, count, fields, label, list_items, request, scaled, set, Doc};

/// Shares are tracked in this fraction of a cent so equal splits stay exact.
/// It is the least common multiple of every allowed group size.
const PARTS: i128 = 27_720;
const MAX_PEOPLE: usize = 12;

#[derive(Default)]
struct Rules<'a> {
    people: Option<Vec<&'a str>>,
    layout: bool,
    payer_rule: bool,
    /// The word that stands for the whole group.
    all: Option<&'a str>,
    net: bool,
    reply: bool,
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    let mut sizes = Vec::new();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^([a-z0-9]+) (?:[a-z]+) (?:shared|split|went on|took|rented|booked) ([a-z' -]+): (.+)$").captures(s) {
            let people = list_items(c.get(3)?.as_str());
            if !label(c.get(2)?.as_str()) || !people.iter().all(|p| re!(r"^[A-Z][A-Za-z'-]*$").is_match(p)) {
                return None;
            }
            sizes.push(count(c.get(1)?.as_str())?);
            set(&mut r.people, people)?;
        } else if re!(r"(?i)^each (?:line|row|entry) (?:shows|gives|lists|is) who paid, the amount in dollars,? and (?:the people|who|those) the cost is (?:divided|split|shared) (?:between|among|amongst)(?: in equal parts| equally| in equal shares)$").is_match(s) {
            r.layout = true;
        } else if re!(r"(?i)^the payer (?:takes|has|gets|pays) a share only if (?:listed|named|included) among them$").is_match(s) {
            r.payer_rule = true;
        } else if let Some(c) = re!(r#"(?i)^"([a-z]+)" means (?:all ([a-z0-9]+)|the whole group|every one of them)$"#).captures(s) {
            set(&mut r.all, c.get(1)?.as_str())?;
            if let Some(n) = c.get(2) {
                sizes.push(count(n.as_str())?);
            }
        } else if re!(r"(?i)^for each person,? (?:work out|find|compute|calculate) the net position: the total they paid minus the total of their shares$").is_match(s) {
            r.net = true;
        } else {
            let c = re!(r"(?i)^a json object mapping each (?:of the ([a-z0-9]+) names|name|person) to that net amount as a number(?: \(positive means the group owes them, negative means they owe\))?$").captures(request(s)?)?;
            if std::mem::replace(&mut r.reply, true) {
                return None;
            }
            if let Some(n) = c.get(1) {
                sizes.push(count(n.as_str())?);
            }
        }
    }
    let size = i64::try_from(r.people.as_ref()?.len()).ok()?;
    sizes.iter().all(|n| *n == size).then_some(r)
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let people = r.people?;
    if !r.layout || !r.net || !r.reply || !(2..=MAX_PEOPLE).contains(&people.len()) {
        return None;
    }
    for (i, person) in people.iter().enumerate() {
        if people
            .iter()
            .skip(i + 1)
            .any(|other| other.eq_ignore_ascii_case(person))
        {
            return None;
        }
    }
    let (first, rest) = doc.rows.split_first()?;
    let header = fields(first, '|');
    let [paid, amount, split] = header.as_slice() else {
        return None;
    };
    let titled =
        |cell: &str, words: &[&str]| words.iter().any(|w| cell.to_ascii_lowercase().contains(w));
    if !titled(paid, &["paid", "payer"])
        || !titled(amount, &["amount", "cost"])
        || !titled(split, &["split", "between", "shared", "among"])
    {
        return None;
    }
    let index = |name: &str| people.iter().position(|p| *p == name);
    let mut net = vec![0_i128; people.len()];
    for row in rest {
        let cells = fields(row, '|');
        let [payer, amount, sharers] = cells.as_slice() else {
            return None;
        };
        let payer = index(payer)?;
        let cents = scaled(amount.strip_prefix('$').unwrap_or(amount), 2)?;
        let sharing: Vec<usize> = if r.all.is_some_and(|all| all.eq_ignore_ascii_case(sharers)) {
            (0..people.len()).collect()
        } else {
            sharers
                .split(',')
                .map(|name| index(name.trim()))
                .collect::<Option<_>>()?
        };
        for (i, who) in sharing.iter().enumerate() {
            if sharing.iter().skip(i + 1).any(|other| other == who) {
                return None;
            }
        }
        // Whether an unlisted payer still takes a share must be stated.
        if !sharing.contains(&payer) && !r.payer_rule {
            return None;
        }
        let whole = cents.checked_mul(PARTS)?;
        let share = whole / i128::try_from(sharing.len()).ok()?;
        let slot = net.get_mut(payer)?;
        *slot = slot.checked_add(whole)?;
        for who in sharing {
            let slot = net.get_mut(who)?;
            *slot = slot.checked_sub(share)?;
        }
    }
    let mut out = serde_json::Map::new();
    for (person, parts) in people.iter().zip(net) {
        // A net amount that is not whole cents has no stated rounding.
        if parts % PARTS != 0 {
            return None;
        }
        out.insert((*person).to_string(), cents_number(parts / PARTS)?);
    }
    serde_json::to_string(&out).ok()
}
