//! Shared costs settled into each person's net position.

use super::{cents_number, scaled, table, Doc};

/// Shares are tracked in this fraction of a cent so equal splits stay exact.
/// It is the least common multiple of every allowed group size.
const PARTS: i128 = 27_720;
const MAX_PEOPLE: usize = 12;

pub(super) struct Rules<'a> {
    /// The group as named in the rules, when they name it.
    pub(super) people: Vec<&'a str>,
    /// Every head count the rules state.
    pub(super) sizes: Vec<i64>,
    pub(super) payer_rule: bool,
    /// The word that stands for the whole group.
    pub(super) all: Option<&'a str>,
}

pub(super) fn fits(doc: &Doc) -> bool {
    let barred = doc.rows.iter().all(|row| row.matches('|').count() == 2);
    let listed = doc
        .rows
        .iter()
        .all(|row| !row.contains('|') && row.matches(',').count() == 2);
    doc.rows.len() >= 2
        && (barred || listed)
        && doc
            .rows
            .get(1)
            .is_some_and(|row| re!(r"(?:^|[|,]) *\$?\d+(?:\.\d\d)? *(?:[|,]|$)").is_match(row))
}

/// The names in one sharing cell.
fn apart(cell: &str) -> Vec<&str> {
    cell.split([',', ';']).map(str::trim).collect()
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    if header.len() != 3 {
        return None;
    }
    let titled = |at: usize, words: &[&str]| {
        header
            .get(at)
            .is_some_and(|cell| words.iter().any(|w| cell.to_ascii_lowercase().contains(w)))
    };
    // The columns may come in any order; their titles say which is which.
    let money = |at: usize| {
        body.iter().all(|row| {
            row.get(at)
                .is_some_and(|c| scaled(c.strip_prefix('$').unwrap_or(c), 2).is_some())
        })
    };
    let amount_at = (0..3).find(|at| money(*at))?;
    let paid_at = (0..3).find(|at| {
        *at != amount_at && titled(*at, &["paid", "payer", "pays", "who", "buyer", "from"])
    })?;
    let split_at = (0..3).find(|at| *at != amount_at && *at != paid_at)?;
    if !titled(
        amount_at,
        &["amount", "cost", "dollars", "sum", "price", "total", "$"],
    ) || !titled(
        split_at,
        &[
            "split",
            "between",
            "shared",
            "among",
            "share",
            "for",
            "divided",
            "participants",
            "sharers",
            "with",
            "apportioned",
            "allocated",
            "beneficiaries",
            "charged",
            "borne",
            "whom",
        ],
    ) || titled(split_at, &["paid", "payer", "pays", "buyer"])
    {
        return None;
    }
    let body: Vec<Vec<&str>> = body
        .iter()
        .map(|row| {
            [paid_at, amount_at, split_at]
                .iter()
                .map(|at| row.get(*at).copied())
                .collect::<Option<Vec<&str>>>()
        })
        .collect::<Option<_>>()?;
    // Names are single capitalised words; anything else in the sharing
    // column is the word for the whole group.
    let mut names: Vec<&str> = Vec::new();
    let mut groups: Vec<&str> = Vec::new();
    for cells in &body {
        let (payer, sharers) = (*cells.first()?, *cells.get(2)?);
        for name in std::iter::once(payer).chain(apart(sharers)) {
            if re!(r"^[A-Z][A-Za-z'-]*$").is_match(name) && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    for cells in &body {
        let sharers = *cells.get(2)?;
        if apart(sharers).iter().any(|name| !names.contains(name)) {
            groups.push(sharers);
        }
    }
    let r = super::expenses_roles::read_rules(doc, &names, &groups)?;
    let mut people = r.people.clone();
    let listed = !people.is_empty();
    let whole = |cell: &str| match r.all {
        Some(all) => all.eq_ignore_ascii_case(cell),
        None => matches!(cell, "everyone" | "everybody" | "all"),
    };
    // Without a list in the rules, the group is whoever the records name.
    if !listed {
        for cells in &body {
            let (payer, sharers) = (*cells.first()?, *cells.get(2)?);
            let named = apart(sharers).into_iter().filter(|s| !whole(s));
            for name in std::iter::once(payer).chain(named) {
                if !re!(r"^[A-Z][A-Za-z'-]*$").is_match(name) {
                    return None;
                }
                if !people.contains(&name) {
                    people.push(name);
                }
            }
        }
        if r.sizes.is_empty() {
            return None;
        }
    }
    let size = i64::try_from(people.len()).ok()?;
    if r.sizes.iter().any(|n| *n != size) || !(2..=MAX_PEOPLE).contains(&people.len()) {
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
    let index = |name: &str| people.iter().position(|p| *p == name);
    let mut net = vec![0_i128; people.len()];
    for cells in &body {
        let [payer, amount, sharers] = cells.as_slice() else {
            return None;
        };
        let payer = index(payer)?;
        let cents = scaled(amount.strip_prefix('$').unwrap_or(amount), 2)?;
        let sharing: Vec<usize> = if whole(sharers) {
            (0..people.len()).collect()
        } else {
            apart(sharers)
                .into_iter()
                .map(index)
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
        let whole_cost = cents.checked_mul(PARTS)?;
        let share = whole_cost / i128::try_from(sharing.len()).ok()?;
        let slot = net.get_mut(payer)?;
        *slot = slot.checked_add(whole_cost)?;
        for who in sharing {
            let slot = net.get_mut(who)?;
            *slot = slot.checked_sub(share)?;
        }
    }
    let mut out = crate::harness::ordered::Object::new();
    for (person, parts) in people.iter().zip(net) {
        // A net amount that is not whole cents has no stated rounding.
        if parts % PARTS != 0 {
            return None;
        }
        out.insert((*person).to_string(), cents_number(parts / PARTS)?);
    }
    Some(out.to_string())
}
