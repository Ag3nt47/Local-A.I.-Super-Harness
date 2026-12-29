//! The parts of a delivery charge: zones, prices, surcharges and what goes free.

use super::{Grid, Kind, Sent, UNIT};

/// Where a sentence names zones of the table, in order: (from, to, zone).
/// A one-letter zone before a lower-case word is the article.
pub(super) fn zones_in(s: &Sent, zones: &[&str]) -> Vec<(usize, usize, usize)> {
    let bytes = s.raw.as_bytes();
    let mut out = Vec::new();
    for (z, zone) in zones.iter().enumerate() {
        for (at, _) in s.raw.match_indices(zone) {
            let end = at + zone.len();
            let edge = |i: Option<usize>| {
                i.and_then(|i| bytes.get(i))
                    .is_none_or(|b| !b.is_ascii_alphanumeric())
            };
            let article = zone.len() == 1
                && re!(r"(?-u)^ [a-z]").is_match(s.raw.get(end..).unwrap_or(""))
                && !re!(r"(?-u)^ (?:and|or)\b").is_match(s.raw.get(end..).unwrap_or(""));
            if edge(at.checked_sub(1)) && edge(Some(end)) && !article {
                out.push((at, end, z));
            }
        }
    }
    out.sort_unstable();
    out
}

/// A price and the zones it is for; no zones when it is for all.
pub(super) struct Priced {
    pub(super) amount: i128,
    pub(super) zones: Vec<usize>,
}

/// The prices of one sentence with the zones each is said for. Names come
/// before their prices or after them, the same way through the sentence.
pub(super) fn priced(s: &Sent, zones: &[&str]) -> Option<Vec<Priced>> {
    let prices = s.open(Kind::Money);
    let named = zones_in(s, zones);
    let first = prices.first()?;
    // A name before the first price: names lead, all the way.
    let names_first = re!(r"(?-u)[ (:][A-Z][A-Za-z]*:? ?$")
        .is_match(s.raw.get(..first.from).unwrap_or(""))
        || named.iter().any(|n| n.1 <= first.from);
    let last = prices.last()?;
    if names_first && named.iter().any(|n| n.0 >= last.to) {
        return None;
    }
    let mut out = Vec::new();
    for (i, price) in prices.iter().enumerate() {
        let (from, to) = if names_first {
            let from = i
                .checked_sub(1)
                .and_then(|j| prices.get(j))
                .map_or(0, |p| p.to);
            (from, price.from)
        } else {
            (price.to, prices.get(i + 1).map_or(s.raw.len(), |p| p.from))
        };
        let here: Vec<usize> = named
            .iter()
            .filter(|n| (from..to).contains(&n.0))
            .map(|n| n.2)
            .collect();
        for n in named.iter().filter(|n| (from..to).contains(&n.0)) {
            s.mark(n.0, n.1);
        }
        // A price for a zone no parcel is in: its name must stand there.
        let other = here.is_empty()
            && names_first
            && re!(r"(?-u)[ (]?[A-Z][a-z]+:? ?$").is_match(s.raw.get(from..to).unwrap_or(""));
        s.use_num(price);
        if !other {
            out.push(Priced {
                amount: price.value,
                zones: here,
            });
        }
    }
    Some(out)
}

/// How much more an express parcel pays, as a fraction over `UNIT`.
pub(super) fn factor(s: &Sent) -> Option<i128> {
    let mut found: Option<i128> = None;
    let mut set = |value: i128| {
        let fresh = found.is_none();
        found = Some(value);
        fresh
    };
    for n in s.open(Kind::Plain) {
        let times = re!(r"(?-u)^ ?(?:times|x\b|\*)").find(s.after(n.to, 7));
        let lead = re!(r"(?-u)(?:\bx|\btimes|\bby|\*) ?$").is_match(s.before(n.from, 6))
            || s.text(n.from, n.to).starts_with('x');
        if times.is_none() && !lead {
            continue;
        }
        if let Some(m) = times {
            s.mark(n.to + m.start(), n.to + m.end());
        }
        s.use_num(&n);
        if !set(n.value) {
            return None;
        }
    }
    for n in s.open(Kind::Percent) {
        let after = s.after(n.to, 24);
        let before = s.before(n.from, 48);
        let more = re!(
            r"(?-u)^ (?:more|extra|on top|surcharge|uplift|premium|higher|dearer)\b(?: than\b)?"
        )
        .find(after);
        let adds = re!(r"(?-u)\b(?:adds?|adding|plus|surcharge of|extra|uplift of|increase of|increas\w+ (?:[a-z']+ ){0,4}by|raise[sd]? by|rises? by|higher by|goes up by|up by|another) (?:an? )?(?:\w+ )?$").find(before);
        if more.is_none() && adds.is_none() {
            return None;
        }
        if let Some(m) = more {
            s.mark(n.to + m.start(), n.to + m.end());
        }
        if let Some(m) = adds {
            let base = n.from - before.len();
            s.mark(base + m.start(), base + m.end());
        }
        s.use_num(&n);
        if !set(UNIT + n.value / 100) || n.value % 100 != 0 {
            return None;
        }
    }
    if s.takes(re!(
        r"(?-u)\b(?:one and a half times|time and a half|half as much again)\b"
    )) > 0
        && !set(UNIT * 3 / 2)
    {
        return None;
    }
    if s.takes(re!(r"(?-u)\b(?:double|doubles|doubled|twice)\b")) > 0 && !set(UNIT * 2) {
        return None;
    }
    found.filter(|f| *f > UNIT && *f <= 10 * UNIT)
}

/// Which zones a free parcel may be in, and whether express parcels are
/// shut out, from the sentence that gives the rule.
pub(super) fn open_to(s: &Sent, zones: &[&str], express: &[(usize, usize)]) -> Option<Vec<bool>> {
    let wide = re!(r"(?-u)\b(?:unless|except|exceptions?|excluding|apart from|other than|barring|save for|excludes?|but not)\b")
        .find(&s.low)
        .map(|m| m.start());
    if re!(r"(?-u)\b(?:unless|except)\b").find_iter(&s.low).count() > 1 {
        return None;
    }
    let narrow = re!(r"(?-u)\b(?:not|never|no|non|nor|neither|\w+n't|outside)\b");
    let named = zones_in(s, zones);
    // Everything named, flags and zones, in order: a "not" reaches only the
    // next thing named, "unless" everything after it.
    let mut spots: Vec<(usize, usize, Option<usize>)> =
        named.iter().map(|n| (n.0, n.1, Some(n.2))).collect();
    spots.extend(express.iter().map(|e| (e.0, e.1, None)));
    spots.sort_unstable();
    let mut shut: Vec<Option<bool>> = vec![None; zones.len()];
    let mut express_shut = false;
    let mut last_end = 0;
    let mut last_way: Option<bool> = None;
    for (from, to, zone) in spots {
        let turned = s.turned_before(from);
        // "Unless it is not urgent" turns it twice.
        if let Some(w) = wide.filter(|w| *w < from) {
            let rest = s.text(w, from);
            // "But not rush ones and not rural" says it of each in turn.
            if !rest.starts_with("but not") && narrow.is_match(rest) {
                return None;
            }
        }
        let between = s.text(last_end, from);
        let listed = last_way.is_some()
            && re!(r"(?-u)^(?:,| and| or|,? and|,? or|/) ?(?:the )?$").is_match(between);
        let denied = wide.is_some_and(|w| w < from)
            || turned
            || re!(r"(?-u)\b(?:non[- ]?|outside (?:zone |the )?)$").is_match(between);
        last_end = to;
        match zone {
            Some(z) => {
                // Zones in a list go the way of the first.
                let way = if listed {
                    last_way.unwrap_or(denied)
                } else {
                    denied
                };
                last_way = Some(way);
                let slot = shut.get_mut(z)?;
                if slot.is_some_and(|x| x != way) {
                    return None;
                }
                *slot = Some(way);
            }
            None => {
                last_way = None;
                if !denied {
                    return None;
                }
                express_shut = true;
            }
        }
    }
    // "... or anything in the band": an exception that names nothing known.
    let rest = s.low.get(last_end..).unwrap_or("");
    let open_end = re!(r"(?-u)^[a-z ]*?\b(?:and|or)\b");
    if wide.is_some_and(|w| w < last_end) && open_end.is_match(rest) {
        return None;
    }
    if !express_shut {
        return None;
    }
    // Zones named as open leave the rest shut, and the other way round.
    let any_open = shut.contains(&Some(false));
    let any_shut = shut.contains(&Some(true));
    Some(
        shut.iter()
            .map(|way| match way {
                Some(shut) => !shut,
                None => !any_open || any_shut && !any_open,
            })
            .collect(),
    )
}

pub(super) struct Columns {
    pub(super) zone: usize,
    pub(super) weight: usize,
    pub(super) value: usize,
    pub(super) express: usize,
}

pub(super) fn columns(grid: &Grid) -> Option<Columns> {
    let width = grid.head.len();
    if width != 5 {
        return None;
    }
    let flags: Vec<usize> = (0..width).filter(|&c| grid.is_flag(c)).collect();
    let figures: Vec<usize> = (1..width)
        .filter(|&c| grid.is_number(c) && !flags.contains(&c))
        .collect();
    let texts: Vec<usize> = (1..width)
        .filter(|c| !flags.contains(c) && !figures.contains(c))
        .collect();
    let ([express], [a, b], [zone]) = (&flags[..], &figures[..], &texts[..]) else {
        return None;
    };
    let heavy = |c: usize| {
        grid.head.get(c).is_some_and(|h| {
            h.split(' ')
                .any(|w| ["kg", "weight", "kilos", "kilograms", "mass"].contains(&w))
        })
    };
    let (weight, value) = match (heavy(*a), heavy(*b)) {
        (true, false) => (*a, *b),
        (false, true) => (*b, *a),
        _ => return None,
    };
    let kinds = grid.distinct(*zone).len();
    (grid.is_text(*zone) && (2..=6).contains(&kinds) && grid.distinct(0).len() == grid.rows.len())
        .then_some(Columns {
            zone: *zone,
            weight,
            value,
            express: *express,
        })
}
