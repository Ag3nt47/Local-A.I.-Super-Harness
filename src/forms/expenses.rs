//! Shared costs settled into each person's net position.

use super::read::{record_words, Page};
use super::{cents_number, count, scaled, table, Doc, ASKING, LAYOUT_WORDS};

/// Shares are tracked in this fraction of a cent so equal splits stay exact.
/// It is the least common multiple of every allowed group size.
const PARTS: i128 = 27_720;
const MAX_PEOPLE: usize = 12;

struct Rules<'a> {
    /// The group as named in the rules, when they name it.
    people: Vec<&'a str>,
    /// Every head count the rules state.
    sizes: Vec<i64>,
    payer_rule: bool,
    /// The word that stands for the whole group.
    all: Option<&'a str>,
}

const PAYER_WORDS: &[&str] = &[
    "but",
    "named",
    "someone",
    "anyone",
    "column",
    "last",
    "carries",
    "bears",
    "cost",
    "that",
    "takes",
    "take",
    "share",
    "listed",
    "among",
    "owes",
    "owe",
    "portion",
    "own",
    "name",
    "sharing",
    "list",
    "included",
    "named",
    "appears",
    "appear",
    "counted",
    "part",
    "split",
    "bears",
    "bear",
    "pays",
    "pay",
    "person",
    "gets",
    "get",
    "cost",
    "themselves",
    "sharers",
    "column",
    "line",
    "row",
    "mentioned",
    "shown",
    "paid",
    "payer",
    "contributes",
    "chips",
];

const REPLY_WORDS: &[&str] = &[
    "net", "amount", "balance", "position", "person", "names", "figure", "dollars", "each",
    "everyone", "member", "people",
];

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.len() >= 2
        && doc.rows.iter().all(|row| row.matches('|').count() == 2)
        && doc
            .rows
            .get(1)
            .is_some_and(|row| re!(r"\| *\$?\d+(?:\.\d\d)? *\|").is_match(row))
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let sentences = doc.sentences();
    let rows = doc.rows.get(1..)?;
    let mut page = Page::new(&sentences, record_words(rows), &["positive", "negative"]);
    let mut sizes = Vec::new();
    // The group, named one by one.
    let mut people = Vec::new();
    if let Some(hit) = page.take(re!(
        r"\b(?:[A-Z][a-z'-]+(?:, [A-Z][a-z'-]+)+,? (?:and|&) [A-Z][a-z'-]+|[A-Z][a-z'-]+ (?:and|&) [A-Z][a-z'-]+)\b"
    )) {
        for name in hit.get(0)?.split([',', ' ', '&']) {
            if !name.is_empty() && name != "and" {
                people.push(name);
            }
        }
        if let Some(lead) = page.take_in(hit.at, re!(concat!(r"(?i)^(?:the )?", num!(), r" [a-z]+\b"))) {
            sizes.push(count(lead.get(1)?)?);
        }
    }
    // The word for the whole group.
    let all = match page.take(re!(concat!(
        r#"(?i)"([a-z ]+)" (?:means|stands for|is short for|refers to|denotes|is shorthand for|covers|indicates|=) (?:all(?: "#,
        num!(),
        r")?|the (?:whole|entire|full) group(?: of ",
        num!(),
        r")?|every one of (?:them|the ",
        num!(),
        r")|each of the ",
        num!(),
        r"|the ",
        num!(),
        r"|everybody|everyone|every member(?: of the group)?)(?: of them| people| names| members)?"
    ))) {
        Some(hit) => {
            for group in 2..=6 {
                if let Some(n) = hit.get(group) {
                    sizes.push(count(n)?);
                }
            }
            Some(hit.get(1)?)
        }
        None => None,
    };
    for hit in page.all(re!(concat!(
        r"(?i)\b(?:all|each of the|of the|the|group of|party of) ",
        num!(),
        r"(?: (?:names|people|of them|friends|members|persons))?\b"
    ))) {
        sizes.push(count(hit.get(1)?)?);
    }
    // Costs are split in equal parts.
    page.take(re!(r"(?i),? ?\b(?:(?:is |are |gets? |be )?(?:split|divided|shared|spread|cut) (?:up )?)?(?:always )?(?:in |into |as )?(?:equal(?:ly)?(?: (?:parts|shares|portions|amounts|measure))?|evenly|even shares|(?:(?:is|are|of|all) )*the same (?:size|amount|value)|identical (?:parts|shares|portions|amounts))\b"))?;
    // A sentence that only says what a line holds.
    let fields = [
        LAYOUT_WORDS,
        &[
            "who", "paid", "amount", "dollars", "share", "payer", "cost", "person", "people",
            "sharing", "between", "among", "it", "bill", "expense", "payment", "sharer", "buyer",
            "price", "purchase", "spender", "sum", "total", "split", "shared", "whom", "spent",
            "bought", "covers", "benefits",
        ],
    ]
    .concat();
    // Field names may be set apart by the same bars as the fields.
    for at in 0..page.len() {
        if re!(r"(?i)\b(?:lines?|rows?|entry|entries|records?)\b").is_match(page.text(at)) {
            page.all_in(at, re!(r"\|"));
        }
    }
    page.bag(&["line|row|entry|record|table|column"], &fields, &[], 3);
    // Whether a payer outside the list still takes a share.
    let payer_rule = page
        .bag(
            &["only", "if|when|where", "payer|paid|pays|paying|whoever|buyer"],
            PAYER_WORDS,
            &[],
            1,
        )
        .is_some()
        // The same rule said from the other side: not listed, no share.
        || page
            .bag(
                &[
                    "not|unless|isn't|aren't|absent|missing|outside",
                    "no|nothing|none|zero",
                    "payer|paid|pays|paying|whoever|buyer",
                ],
                &[PAYER_WORDS, &["if", "when", "where", "then", "sharer", "of", "it"]].concat(),
                &[],
                1,
            )
            .is_some()
        // Or with the second "not" on the verb: "... does not share it".
        || page
            .find(re!(r"(?i)\b(?:does not|doesn't|will not|won't|never|does not have to|need not) (?:share|take|pay|owe|get|bear|carry|split|cover)\b"))
            .first()
            .is_some_and(|hit| {
                page.bag_fits_after(
                    hit,
                    &[
                        "not|unless|isn't|aren't|absent|missing|outside",
                        "payer|paid|pays|paying|whoever|buyer",
                    ],
                    &[PAYER_WORDS, &["if", "when", "where", "then", "sharer", "of", "it"]].concat(),
                )
            });
    // The sign of the answer: paid minus owed, positive when owed money.
    let defined = page
        .take(re!(r"(?i)\b(?:the )?(?:(?:total|sum|everything|all|amount|what) )?(?:(?:that |of what )?(?:they|he|she|the person|that person) )?(?:have |has )?(?:paid|spent|put in|laid out)(?: out)?,? (?:minus|less|take away) (?:the )?(?:(?:total|sum|everything|all) )?(?:of )?(?:the |their |his or her |that |each )?(?:[a-z]+'s )?(?:own )?(?:(?:shares?|portions?)(?: (?:they|he|she) (?:owe|owes|owed))?|owed|what (?:they|he or she|that person) owes?|amount owed)\b"))
        .is_some();
    // Whoever is owed or owes must be the person, never the group.
    let group = |hit: &super::read::Hit, at: usize| {
        hit.get(at).is_some_and(|noun| {
            [
                "group", "others", "rest", "everyone", "party", "house", "team", "pot", "kitty",
            ]
            .contains(&noun.to_ascii_lowercase().as_str())
        })
    };
    let owed = match page.take(re!(r"(?i)\(?\b(?:(?:where|with|and|so) )?(?:a )?positive(?: (?:figure|number|value|amount|balance|one))?(?: (?:means|shows|indicates|is|=|for|when|if)|:)(?: that)? (?:the group owes them|the others owe them|(?:the others|the rest|everyone else) owe (?:that|the) person|they are owed(?: money)?|(?:he or she|someone) is owed(?: money)?|money is owed to them|owed to them|they get money back|they are in credit|(?:the|that|a|each) ([a-z]+) is owed(?: money)?)\b")) {
        Some(hit) if group(&hit, 1) => return None,
        found => found.is_some(),
    };
    let owing = match page.take(re!(r"(?i),? ?\b(?:and )?(?:a )?negative(?: (?:figure|number|value|amount|balance|one))?(?: (?:means|shows|indicates|is|=|for|when|if)|:)?(?: that)? (?:they owe|he or she owes|they are in debt|(?:the|that|a|each) ([a-z]+) owes)(?: it| money| the group| the others)?\b\)?")) {
        Some(hit) if group(&hit, 1) => return None,
        found => found.is_some(),
    };
    if !(defined || (owed && owing)) {
        return None;
    }
    page.bag(
        &[
            "json",
            "object|mapping|map|dictionary",
            "net|amount|balance|position|figure|number",
        ],
        &[ASKING, REPLY_WORDS].concat(),
        &[],
        0,
    )?;
    page.settled().then_some(Rules {
        people,
        sizes,
        payer_rule,
        all,
    })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    let [paid, amount, split] = header.as_slice() else {
        return None;
    };
    let titled =
        |cell: &str, words: &[&str]| words.iter().any(|w| cell.to_ascii_lowercase().contains(w));
    if !titled(paid, &["paid", "payer", "pays", "who", "buyer", "from"])
        || !titled(
            amount,
            &["amount", "cost", "dollars", "sum", "price", "total", "$"],
        )
        || !titled(
            split,
            &[
                "split", "between", "shared", "among", "share", "for", "divided",
            ],
        )
    {
        return None;
    }
    let r = read_rules(doc)?;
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
            let named = sharers.split(',').map(str::trim).filter(|s| !whole(s));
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
        let whole_cost = cents.checked_mul(PARTS)?;
        let share = whole_cost / i128::try_from(sharing.len()).ok()?;
        let slot = net.get_mut(payer)?;
        *slot = slot.checked_add(whole_cost)?;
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
