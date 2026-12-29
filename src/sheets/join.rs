//! Totals per group from three tables: records that point at a price list
//! and at a list of members, each member in a group.

use super::exact::{dec, show};
use super::join_states::counted;
use super::{json_reply, leaves_out, names, prose_of, refs, same, Grid, Kind, Page, UNIT};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "each", "every", "per", "then", "also", "too", "both", "whole", "same", "when", "if", "where",
    "once", "total", "totals", "sum", "add", "adds", "added", "adding", "times", "count", "counts",
    "counted", "counting", "but", "while", "still", "other", "another", "either", "first", "after",
    "more", "since", "because", "though", "although", "however", "whereas", "yet", "before",
    "between", "most",
];

struct Model<'a> {
    records: &'a Grid<'a>,
    prices: &'a Grid<'a>,
    members: &'a Grid<'a>,
    /// Columns of the records: price key, member key, quantity, state.
    to_price: usize,
    to_member: usize,
    quantity: usize,
    state: usize,
    price: usize,
    group: usize,
}

/// The column of `from` whose every value is a key of `to`, if just one is.
fn link(from: &Grid, to: &Grid) -> Option<usize> {
    let keys: Vec<&str> = to.cells(0).collect();
    let mut cols = (0..from.head.len()).filter(|&c| from.cells(c).all(|v| keys.contains(&v)));
    match (cols.next(), cols.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

fn model<'a>(grids: &'a [Grid<'a>]) -> Option<Model<'a>> {
    let keyed = |g: &Grid| g.distinct(0).len() == g.rows.len();
    let mut found = None;
    for (r, records) in grids.iter().enumerate() {
        let mut others = grids
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != r)
            .map(|(_, g)| g);
        let (Some(x), Some(y), None) = (others.next(), others.next(), others.next()) else {
            return None;
        };
        let (Some(to_x), Some(to_y)) = (link(records, x), link(records, y)) else {
            continue;
        };
        if to_x == to_y || !keyed(x) || !keyed(y) || found.is_some() {
            return None;
        }
        found = Some((records, x, to_x, y, to_y));
    }
    let (records, x, to_x, y, to_y) = found?;
    let figures =
        |g: &Grid| -> Vec<usize> { (1..g.head.len()).filter(|&c| g.is_number(c)).collect() };
    let (prices, to_price, members, to_member, price) = match (&figures(x)[..], &figures(y)[..]) {
        ([p], []) => (x, to_x, y, to_y, *p),
        ([], [p]) => (y, to_y, x, to_x, *p),
        _ => return None,
    };
    let rest: Vec<usize> = (0..records.head.len())
        .filter(|c| *c != to_price && *c != to_member)
        .collect();
    let whole: Vec<usize> = rest
        .iter()
        .copied()
        .filter(|&c| records.is_whole(c))
        .collect();
    let states: Vec<usize> = rest
        .iter()
        .copied()
        .filter(|&c| {
            let kinds = records.distinct(c);
            records.is_text(c) && (2..=6).contains(&kinds.len()) && kinds.len() < records.rows.len()
        })
        .collect();
    let ([quantity], [state]) = (&whole[..], &states[..]) else {
        return None;
    };
    // Besides these there may be one column that numbers the records.
    let spare = rest
        .iter()
        .filter(|c| *c != quantity && *c != state)
        .count();
    if spare > 1
        || rest.iter().any(|&c| {
            c != *quantity && c != *state && records.distinct(c).len() != records.rows.len()
        })
    {
        return None;
    }
    // The group is the members' column whose values repeat.
    let texts: Vec<usize> = (1..members.head.len())
        .filter(|&c| members.is_text(c))
        .collect();
    let repeated: Vec<usize> = texts
        .iter()
        .copied()
        .filter(|&c| members.distinct(c).len() < members.rows.len())
        .collect();
    let group = match (&repeated[..], &texts[..]) {
        ([g], _) => *g,
        ([], [g]) => *g,
        _ => return None,
    };
    Some(Model {
        records,
        prices,
        members,
        to_price,
        to_member,
        quantity: *quantity,
        state: *state,
        price,
        group,
    })
}

pub(super) fn solve(page: &Page) -> Option<String> {
    if page.grids.len() != 3 {
        return None;
    }
    let m = model(&page.grids)?;
    let prose = prose_of(page)?;
    if !json_reply(&prose, false) {
        return None;
    }
    for s in &prose.sents {
        if s.has(re!(r"(?-u)\b(?:decimals?|d\.p|cents|pence|rounded|nearest|thousands?|average|mean|median|largest|smallest|highest|lowest|top|(?:the|which|whose|who|did) best|best[- ][a-z]+ing)\b")) {
            return None;
        }
        // "the fee from the second list"
        s.takes(re!(
            r"(?-u)\b(?:first|second|third|1st|2nd|3rd|last) (?:list|table|sheet|block)\b"
        ));
        // "Three tables: one of pupils, one of books and one of loans."
        if s.has(re!(r"(?-u)\b(?:three|3) (?:tables|lists|sheets|blocks)\b")) {
            s.takes(re!(r"(?-u)\b(?:one|another|the other|the third) (?:of|for|with|lists?|is|has|gives|shows)\b"));
        }
        // "the three tables"
        for n in s
            .nums
            .iter()
            .filter(|n| n.kind == Kind::Word && n.value == 3)
        {
            if re!(r"(?-u)^ (?:\w+ )?(?:tables|lists|sheets|files|blocks|sets|schedules|tabs|extracts)\b").is_match(s.after(n.to, 20)) {
                s.use_num(n);
            }
        }
    }
    // A record is worth its quantity times the price: this must be said.
    let mut multiplied = false;
    for s in &prose.sents {
        if s.takes(re!(r"(?-u)\btimes\b|\bmultipl\w+|\bproduct\b| x | \* ")) > 0 {
            multiplied = true;
            s.touch(&[]);
        }
    }
    // "a 3 hour hire of a craft with fee 5 is worth 15": the product shown.
    for s in &prose.sents {
        if let [a, b, c] = s.open(Kind::Plain)[..] {
            let product = a.value.checked_mul(b.value) == c.value.checked_mul(UNIT);
            if product
                && a.value > UNIT
                && b.value > UNIT
                && s.has(re!(r"(?-u)\b(?:worth|costs?|comes? to|is|brings? in|=)\b"))
            {
                multiplied = true;
                s.takes(re!(r"(?-u)\bper (?:day|week|hour)\b"));
                for n in [a, b, c] {
                    s.use_num(&n);
                }
                s.touch(&[]);
            }
        }
    }
    if !multiplied {
        return None;
    }
    // Totals are asked per group, not per anything else the tables name.
    let group_head = m.members.head.get(m.group)?;
    let mut others: Vec<&String> = Vec::new();
    others.extend(
        m.prices
            .head
            .iter()
            .enumerate()
            .filter(|(c, _)| *c != m.price)
            .map(|(_, h)| h),
    );
    others.extend(
        m.members
            .head
            .iter()
            .enumerate()
            .filter(|(c, _)| *c != m.group)
            .map(|(_, h)| h),
    );
    others.extend(m.records.head.iter());
    let m_price = m
        .prices
        .head
        .get(m.price)
        .map_or(String::new(), |h| h.to_ascii_lowercase());
    for s in &prose.sents {
        for m in re!(
            r"(?-u)\b(?:per|by|for each|for every|broken down by|split by|grouped by)(?: (?:the|its|their|a|an))? (\w+)\b"
        )
        .captures_iter(&s.low)
        {
            let word = m.get(1).map_or("", |w| w.as_str());
            if !same(group_head, word) && others.iter().any(|h| same(h, word)) && word != "id" {
                // "price per seat" names what one unit is, not a grouping.
                let unit = s.before(m.get(0).map_or(0, |a| a.start()), 24);
                // "Runs by drivers based there" says whose the runs are.
                let owner = re!(r"(?-u)^s? (?:who (?:are|live|were) )?(?:based|living|registered|enrolled|from|in|at)? ?(?:there|(?:in|at) it)\b")
                    .is_match(s.after(m.get(0).map_or(0, |a| a.end()), 40));
                // "The takings per session": the price column under its own name.
                let priced = m_price.split(' ').any(|w| unit.trim_end().ends_with(w) && w.len() > 2);
                // "Buys apples by the crate": how the price is set.
                let sold = re!(r"(?-u)\b(?:buys?|sells?|sold|bought|paid|pays?|charges?|charged|priced|hires?|rents?|lets?)(?: [a-z]+){0,2} $").is_match(unit);
                if !owner && !priced && !sold && !re!(r"(?-u)(?:price|fee|rate|cost|charge|(?:price|fee|rate|cost|charge|amount) is|multipl\w+|divid\w+|worth|paid|pay|pays) $").is_match(unit) {
                    return None;
                }
            }
        }
    }
    // "The town of a hire is its paddler's town", "town total = the sum of
    // its hires": what the group is, or what its total is.
    let member_heads = [m.records.head.get(m.to_member)?, &m.members.title];
    for s in &prose.sents {
        let member = member_heads.iter().any(|h| !s.phrase(h).is_empty());
        let sum = s.has(re!(r"(?-u)\b(?:sum|totals?|add\w*)\b"));
        if !s.phrase(group_head).is_empty() && (member || sum) {
            // "... from the paddler, not from the craft".
            for h in [&m.prices.title, m.prices.head.get(1)?] {
                for (from, to) in s.phrase(h) {
                    let lead = s.before(from, 16);
                    if let Some(m) =
                        re!(r"(?-u)\b(?:and )?not (?:from |of |by |on )?(?:the |its )?$").find(lead)
                    {
                        s.mark(from - (lead.len() - m.start()), to);
                    }
                }
            }
            s.touch(&[]);
        }
    }
    let states = m.records.distinct(m.state);
    let ways = counted(&prose, &states)?;
    // Groups that took nothing: listed with a zero, or left out.
    let mut zeros: Option<bool> = None;
    for s in &prose.sents {
        let zero = s.nums.iter().any(|n| n.kind == Kind::Plain && n.value == 0)
            || s.has(re!(
                r"(?-u)\b(?:zero|nothing|nil|none|no (?:income|money|takings|revenue|sales|total|earnings|records|\w+ at all))\b"
            ))
            || !s.phrase(group_head).is_empty() && s.has(re!(r"(?-u)\bwithout (?:any )?[a-z]+\b"));
        if !zero || states.iter().any(|state| names(s, state)) {
            continue;
        }
        let drop = s.has(leaves_out());
        let kept = leaves_out().find_iter(&s.low).any(|m| {
            re!(r"(?-u)\b(?:not|never|\w+n't|rather than|instead of)(?: \w+)? $")
                .is_match(s.text(0, m.start()))
        });
        let shown = s.has(re!(
            r"(?-u)\b(?:appears?|list|listed|includ\w+|still|show|shown|shows|report|reported|present|in the (?:answer|reply|output|result|object)|see it|keep|kept|has to be|have to be|must be|must|too|as well|even|(?:with|gets?|give|gives|given|have|has|having|at|of|write|put|as|enter|record|use|is|be)(?: (?:a|an|the|value|total|of|figure|down)){0,3} (?:0|zero))\b"
        ));
        let way = match (drop, kept, shown) {
            (true, true, _) | (false, _, true) => true,
            (true, false, false) => false,
            _ => continue,
        };
        if zeros.is_some_and(|z| z != way) {
            return None;
        }
        zeros = Some(way);
        for n in s
            .nums
            .iter()
            .filter(|n| n.kind == Kind::Plain && n.value == 0)
        {
            s.use_num(n);
        }
        s.takes(leaves_out());
        s.takes(re!(
            r"(?-u)\b(?:at least one|only|no (?:\w+ )?(?:at all)?)\b"
        ));
        s.touch(&[
            "not", "no", "never", "nothing", "none", "without", "don't", "doesn't", "isn't",
            "aren't", "didn't", "even", "nil", "instead",
        ]);
    }
    // No sentence may single out a member, a group or a priced thing.
    let mut values: Vec<&str> = Vec::new();
    for grid in [m.members, m.prices] {
        for c in 0..grid.head.len() {
            if !grid.is_number(c) {
                values.extend(grid.cells(c));
            }
        }
    }
    if prose
        .sents
        .iter()
        .any(|s| values.iter().any(|v| names(s, v)))
    {
        return None;
    }
    if prose.against(re!(r"(?-u)\bobject with an? (?:[a-z]+ )?total\b|\b(?:at|by) (?:the |an? )?(?:old|new|other|half|reduced|full|lower|higher|usual|normal) (?:rate|price|fee)\b|\b(?:dash|blank|null|n/a|minus)\b|\bits total to each\b|\bnegative\b|\b(?:cross out|drop|ignore|skip|exclude|omit|remove|leave out) no\b")) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:has|have|had|with|but|made|took|take|takes|brought|bring|brings|earned|earns|is|there's|without|if|for which) (?:in )?(?:no|nothing|none)\b|\bwithout (?:sales|any|income|takings|revenue)\b|\bnot from the [a-z]+$|\bwas no\b|\bnobody (?:paid|pays) for (?:those|them|these)\b|\b(?:don't|dont|do not) (?:just )?leave (?:the |any |them |it )?(?:[a-z]+ )?(?:off|out)\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(&page.grids), &values) {
        return None;
    }
    let groups = m.members.distinct(m.group);
    let mut sums: Vec<i128> = vec![0; groups.len()];
    for row in &m.records.rows {
        let state = row.get(m.state)?;
        if !ways.iter().find(|(k, _)| k == state)?.1 {
            continue;
        }
        let member = m
            .members
            .rows
            .iter()
            .find(|r| r.first() == row.get(m.to_member))?;
        let priced = m
            .prices
            .rows
            .iter()
            .find(|r| r.first() == row.get(m.to_price))?;
        let at = groups.iter().position(|g| Some(g) == member.get(m.group))?;
        let worth = dec(row.get(m.quantity)?)?.checked_mul(dec(priced.get(m.price)?)?)? / UNIT;
        let slot = sums.get_mut(at)?;
        *slot = slot.checked_add(worth)?;
    }
    let has_zero = sums.contains(&0);
    let keep_zeros = match (zeros, has_zero) {
        (Some(way), _) => way,
        (None, false) => true,
        (None, true) => return None,
    };
    let mut out = serde_json::Map::new();
    for (group, sum) in groups.iter().zip(sums) {
        // Totals are whole numbers of money here.
        if sum % UNIT != 0 {
            return None;
        }
        if sum != 0 || keep_zeros {
            out.insert(group.to_string(), serde_json::from_str(&show(sum)).ok()?);
        }
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
