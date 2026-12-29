//! Networks of named places: the shortest route between two of them, and
//! the cheapest set of links that joins them all.
use super::read::{eat_impersonal, reply, same_unit, units_after_in, Piece, Reply, TRAVEL};
use super::{assign, object, once, Sentence};

const MAX_PLACES: usize = 40;
const MAX_LINKS: usize = 200;

struct Graph {
    places: Vec<String>,
    links: Vec<(usize, usize, u64)>,
    unit: Option<String>,
    /// The sentence the list of links stands in.
    home: usize,
}

impl Graph {
    fn place(&self, name: &str) -> Option<usize> {
        self.places
            .iter()
            .position(|known| known.eq_ignore_ascii_case(name))
    }

    fn link(&self, a: &str, b: &str) -> Option<usize> {
        let (a, b) = (self.place(a)?, self.place(b)?);
        self.links
            .iter()
            .position(|&(x, y, _)| (x, y) == (a, b) || (x, y) == (b, a))
    }

    fn add_place(&mut self, name: &str) -> Option<usize> {
        if let Some(at) = self.place(name) {
            return Some(at);
        }
        if self.places.len() >= MAX_PLACES {
            return None;
        }
        self.places.push(name.to_string());
        Some(self.places.len() - 1)
    }
}

// "Avon-Brook 7, Avon to Crag: 12 km and Brook-Crag (4)": the one run of
// two-way links in the question, each pair at most once.
fn links(pieces: &mut [Piece]) -> Option<Graph> {
    let opening = re!(r"\b[a-z][a-z0-9']*(?: ?- ?| to )[a-z][a-z0-9']*(?: ?:| ?=| is)? \(?\d");
    let entry = re!(
        r"^(?:and )?([a-z][a-z0-9']*)(?: ?- ?| to )([a-z][a-z0-9']*)(?: ?:| ?=| is)? \(?(\d{1,6})\b(?: ?([a-z]+)\b)?\)?"
    );
    let gap = re!(r"^(?:, and |; and |, |; | and )");
    let home = pieces.iter().position(|piece| piece.has(opening))?;
    let piece = pieces.get_mut(home)?;
    let mut graph = Graph {
        places: Vec::new(),
        links: Vec::new(),
        unit: None,
        home,
    };
    let mut units: Vec<Option<&str>> = Vec::new();
    let mut at = opening.find(piece.low())?.start();
    while let Some((found, end)) = piece.take_from(entry, at) {
        let (a, b) = (found.get(1)?, found.get(2)?);
        let length: u64 = found.get(3)?.parse().ok()?;
        if length == 0 || graph.link(a, b).is_some() || graph.links.len() >= MAX_LINKS {
            return None;
        }
        let (a, b) = (graph.add_place(a)?, graph.add_place(b)?);
        if a == b {
            return None;
        }
        graph.links.push((a, b, length));
        // "5 and Oak-Quay 9": the word after the number joins two entries.
        let joined = found
            .get(4)
            .is_some_and(|word| word.eq_ignore_ascii_case("and"));
        units.push(found.get(4).filter(|_| !joined));
        at = match piece.take_from(gap, end) {
            Some((_, next)) => next,
            None if joined => end + 1,
            None => break,
        };
    }
    // Units are written on every entry or on none, and there is one list.
    let written = units.iter().flatten().count();
    let alike = units
        .iter()
        .flatten()
        .all(|unit| units.iter().flatten().all(|other| same_unit(unit, other)));
    if graph.links.is_empty()
        || !alike
        || (written != 0 && written != units.len())
        || pieces.iter().any(|piece| piece.has(opening))
    {
        return None;
    }
    graph.unit = units
        .first()
        .copied()
        .flatten()
        .map(str::to_ascii_lowercase);
    Some(graph)
}

/// A spelled-out list of the places and every stated count of them must
/// agree with the places the links name.
fn tally(pieces: &mut [Piece], graph: &Graph) -> Option<()> {
    let mut nouns: Vec<Vec<String>> = Vec::new();
    for piece in pieces.iter_mut() {
        // Runs of three or more place names joined by commas and "and".
        let words: Vec<(usize, usize)> = piece
            .words()
            .into_iter()
            .map(|(at, word)| (at, at + word.len()))
            .collect();
        let mut run: Vec<(usize, usize)> = Vec::new();
        let mut runs: Vec<Vec<(usize, usize)>> = Vec::new();
        for (from, to) in words {
            if piece.low().get(from..to) == Some("and") && !run.is_empty() {
                continue;
            }
            let name = piece.low().get(from..to).is_some_and(|word| {
                graph.place(word).is_some() && (word.len() > 1 || piece.spelt(from, word) != word)
            });
            let joined = run.last().is_some_and(|(_, last)| {
                matches!(
                    piece.low().get(*last..from),
                    Some(", " | " and " | ", and ")
                )
            });
            if !(name && joined) && run.len() >= 3 {
                runs.push(std::mem::take(&mut run));
            }
            if !(name && joined) {
                run.clear();
            }
            if name {
                run.push((from, to));
            }
        }
        if run.len() >= 3 {
            runs.push(run);
        }
        for run in runs {
            let mut seen = vec![false; graph.places.len()];
            for (from, to) in &run {
                let slot = seen.get_mut(graph.place(piece.low().get(*from..*to)?)?)?;
                if std::mem::replace(slot, true) {
                    return None;
                }
            }
            if seen.contains(&false) {
                return None;
            }
            piece.cross(run.first()?.0..run.last()?.1);
        }
        for (value, after) in piece.counts() {
            if value != graph.places.len() {
                return None;
            }
            nouns.push(after);
        }
    }
    // Every count is a count of the same kind of thing.
    let first = nouns.first();
    let shared = nouns.iter().all(|after| {
        first.is_some_and(|first| {
            first
                .iter()
                .filter(|noun| noun.len() >= 4)
                .any(|noun| after.iter().any(|other| super::same_noun(noun, other)))
        })
    });
    (nouns.is_empty() || shared).then_some(())
}

/// Links named outside the list, such as "the Dell-Eyam road": each is
/// crossed out and returned with the words matched around it. A hyphen
/// between two other words is not a link.
fn named_links<'a>(
    piece: &mut Piece<'a>,
    graph: &Graph,
    pattern: &regex::Regex,
) -> Option<Vec<(usize, &'a str)>> {
    let mut out = Vec::new();
    let mut from = 0;
    for _ in 0..16 {
        let Some(found) = piece
            .low()
            .get(from..)
            .and_then(|rest| pattern.captures(rest))
        else {
            break;
        };
        let all = found.get(0)?;
        let range = from + all.start()..from + all.end();
        if piece.swallowed(pattern, from, range.clone()) {
            return None;
        }
        let name = |first, second| {
            let m = found.get(first).or(found.get(second))?;
            Some(from + m.start()..from + m.end())
        };
        let (a, b) = (name(1, 3)?, name(2, 4)?);
        drop(found);
        from = range.end;
        let (a, b) = (piece.original(a), piece.original(b));
        if graph.place(a).is_none() || graph.place(b).is_none() {
            continue;
        }
        out.push((graph.link(a, b)?, piece.original(range.clone())));
        piece.cross(range);
    }
    Some(out)
}

/// Phrases that only say the list of links is the whole list.
fn eat_listing(piece: &mut Piece) {
    piece.eat_all(re!(
        r"\b(?:the )?(?:complete |full |whole |entire |following )?(?:list|table) of\b|\b(?:the )?(?:complete |full |whole |entire )(?:list|table)\b|\blisted (?:here|below)\b|(?:\band |; |\bthere (?:are|is) |\bby )+no (?:others?|other [a-z]+)(?: exists?| at all)?\b|\bno (?:others?|other [a-z]+) exists?\b|\b(?:between )?(?:these|the following|the listed) pairs\b"
    ));
    eat_impersonal(piece);
}

/// Shortest distance by repeated relaxation; `skip` is a closed link.
fn distance(graph: &Graph, from: usize, to: usize, skip: Option<usize>) -> Option<u64> {
    let mut best: Vec<Option<u64>> = vec![None; graph.places.len()];
    *best.get_mut(from)? = Some(0);
    for _ in 0..graph.places.len() {
        let mut changed = false;
        for (at, &(a, b, length)) in graph.links.iter().enumerate() {
            if Some(at) == skip {
                continue;
            }
            for (near, far) in [(a, b), (b, a)] {
                let Some(so_far) = best.get(near).copied().flatten() else {
                    continue;
                };
                let through = so_far.checked_add(length)?;
                let slot = best.get_mut(far)?;
                if slot.is_none_or(|old| through < old) {
                    *slot = Some(through);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    best.get(to).copied().flatten()
}

pub(super) fn shortest(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, TRAVEL);
    let graph = links(&mut pieces)?;
    let mut declared: Vec<String> = graph.unit.iter().cloned().collect();
    let mut asked: Vec<String> = Vec::new();
    let (mut ends, mut answer) = (None, None);
    let (mut heads, mut goals) = (0, 0);
    let mut shut: Vec<(usize, &str)> = Vec::new();
    let mut open_words = String::new();
    for (at, piece) in pieces.iter_mut().enumerate() {
        let extra: Vec<&str> = declared.iter().map(String::as_str).collect();
        if let Some(found) = reply(piece, &extra) {
            once(&mut answer, found)?;
            continue;
        }
        piece.eat_all(re!(
            r"\b(?:two-way|bidirectional|(?:(?:each |all )?(?:usable|passable|walkable|open|run|runs|running|go|goes|going|work|works|walked|used|travelled|driven|crossed|that can be (?:walked|used|travelled|driven|crossed)|can be (?:walked|used|travelled|driven|crossed)) )?(?:both ways|either way|(?:in )?(?:both|either) directions?))\b"
        ));
        eat_listing(piece);
        // A link said to be out of use, as a fact or as a condition.
        shut.extend(named_links(
            piece,
            &graph,
            re!(
                r"\b(?:(?:on a day|on days|at a time) when |when |if |once |after |while |whenever |should |given that |assuming(?: that)? |now that |because |since |with |suppos(?:e|ing)(?: that)? )?(?:the )?(?:([a-z][a-z0-9']*)-([a-z][a-z0-9']*)(?: [a-z]+)?|(?:between|from|joining|linking|connecting) ([a-z][a-z0-9']*) (?:and|to|with) ([a-z][a-z0-9']*))(?: itself)?(?: is| are| was| were| has been| had been| gets| becomes| being| has| is now)? (?:closed(?: off)?|blocked(?: off)?|shut|flooded|impassable|unusable|unavailable|out of (?:use|action|service|order|commission)|removed|cut(?: off)?|washed (?:out|away)|destroyed|snowed (?:in|under)|under repair|gone|taken away|not (?:open|usable|available|passable|in use)|cannot be used|can't be used|can not be used|may not be used|no longer (?:open|usable|available|passable|in use|there))(?: and (?:so )?(?:cannot|can't|can not|may not|must not) be (?:used|crossed|travelled|driven|taken|passed|walked))?(?: for repairs| for the day| to traffic)?"
            ),
        )?);
        shut.extend(named_links(
            piece,
            &graph,
            re!(
                r"\bwithout(?: using| taking| crossing| going along)? (?:the )?([a-z][a-z0-9']*)-([a-z][a-z0-9']*)(?: [a-z]+)?"
            ),
        )?);
        if let Some(found) = piece.take(re!(
            r"\b(?:when|if|while|with|assuming|provided|given)(?: that)? (?:all|every|each)(?: of)?(?: the)? [a-z]+ (?:(?:is|are|can be|may be|remain|remains|stay|stays) )?(?:open|used|usable|available|in use|passable|clear|working|intact|unblocked)\b"
        )) {
            if !open_words.is_empty() {
                return None;
            }
            open_words = found.get(0)?.to_ascii_lowercase();
        }
        // What is asked for: a length, of the shortest way, between two places.
        let goal = re!(
            r"\b(?:the )?(?:shortest|minimum|least|smallest|minimal)(?: possible)? (?:route|path|way|journey|trip|distance|walk|drive|road distance|travel distance|length)\b"
        );
        let found = piece.eat_all(goal);
        goals += found;
        if found > 0 {
            while let Some(found) = piece.take(re!(
                r"\b(?:from ([a-z][a-z0-9']*) to ([a-z][a-z0-9']*)|between ([a-z][a-z0-9']*) and ([a-z][a-z0-9']*))\b"
            )) {
                let (a, b) = (found.get(1).or(found.get(3))?, found.get(2).or(found.get(4))?);
                once(&mut ends, (graph.place(a)?, graph.place(b)?))?;
            }
        }
        while let Some(found) = piece.take(re!(r"\bhow many ([a-z]+)(?: long| far)?\b")) {
            asked.push(found.get(1)?.to_ascii_lowercase());
            heads += 1;
        }
        heads += piece.eat_all(re!(
            r"\b(?:how (?:long|far)|what(?:'s| is| will be| would be| does)|find|give|determine|compute|calculate|work out|state|report|tell me)\b"
        ));
        piece.eat_all(re!(
            r"\b(?:the )?(?:total |overall )?(?:length|distance|mileage)\b"
        ));
        if at == graph.home || piece.question || found > 0 {
            let units = units_after_in(piece);
            if at == graph.home {
                declared.extend(units);
            } else {
                asked.extend(units);
            }
        }
    }
    tally(&mut pieces, &graph)?;
    const ALLOW: &[&str] = &[
        "only", "all", "every", "each", "then", "again", "when", "there", "between",
    ];
    if pieces
        .iter()
        .any(|piece| !piece.clean(ALLOW) || piece.mentions(&graph.places))
    {
        return None;
    }
    // Every unit that is mentioned is the one the lengths were given in.
    let unit = declared.first();
    let agreed = declared
        .iter()
        .chain(&asked)
        .all(|other| unit.is_some_and(|unit| same_unit(unit, other)));
    let (from, to) = ends?;
    if !agreed || goals == 0 || heads == 0 || from == to || shut.len() > 1 {
        return None;
    }
    let all_open = distance(&graph, from, to, None)?;
    match (answer?, shut.first()) {
        (Reply::Keys(keys), Some((link, words))) => {
            let order = assign(
                &keys,
                [
                    &[
                        "open",
                        "all",
                        "normal",
                        "usual",
                        "before",
                        "first",
                        "full",
                        "base",
                        "original",
                        "initial",
                        "clear",
                        "dry",
                        "regular",
                        "default",
                        "everything",
                        "shortest",
                        "direct",
                    ],
                    &[
                        "closed",
                        "blocked",
                        "shut",
                        "after",
                        "detour",
                        "second",
                        "flooded",
                        "without",
                        "diverted",
                        "closure",
                        "alternate",
                        "alternative",
                        "restricted",
                        "cut",
                        "removed",
                        "diversion",
                    ],
                ],
                [&open_words, &words.to_ascii_lowercase()],
            )?;
            let values = [all_open, distance(&graph, from, to, Some(*link))?];
            let pairs: Vec<(&str, u64)> = keys
                .iter()
                .zip(order)
                .filter_map(|(key, part)| Some((key.as_str(), *values.get(part)?)))
                .collect();
            object(&pairs)
        }
        // One number is wanted: with a link out of use, the question must
        // not also ask about the day when every link is open.
        (Reply::Digits, Some((link, _))) if open_words.is_empty() && heads == 1 => {
            Some(distance(&graph, from, to, Some(*link))?.to_string())
        }
        (Reply::Digits, None) if heads == 1 => Some(all_open.to_string()),
        _ => None,
    }
}

fn root(parent: &mut [usize], mut at: usize) -> Option<usize> {
    for _ in 0..=parent.len() {
        let up = *parent.get(at)?;
        if up == at {
            return Some(at);
        }
        at = up;
    }
    None
}

pub(super) fn spanning(sentences: &[Sentence]) -> Option<String> {
    let mut pieces = Piece::all(sentences, TRAVEL);
    let graph = links(&mut pieces)?;
    // The cost list may not carry units of its own: "in thousands of
    // crowns" could not be compared with a unit written on each entry.
    if graph.unit.is_some() {
        return None;
    }
    let mut units: Vec<String> = Vec::new();
    let mut musts: Vec<usize> = Vec::new();
    let (mut goals, mut joining, mut answer) = (0, false, None);
    for piece in pieces.iter_mut() {
        let extra: Vec<&str> = units.iter().flat_map(|unit| unit.split(' ')).collect();
        if let Some(found) = reply(piece, &extra) {
            once(&mut answer, found)?;
            continue;
        }
        piece.eat_all(re!(
            r"\b(?:two-way|bidirectional|(?:(?:each |all )?(?:usable|passable|walkable|open|run|runs|running|go|goes|going|work|works|walked|used|travelled|driven|crossed|that can be (?:walked|used|travelled|driven|crossed)|can be (?:walked|used|travelled|driven|crossed)) )?(?:both ways|either way|(?:in )?(?:both|either) directions?))\b"
        ));
        eat_listing(piece);
        // Everything is to end up joined together.
        joining |= piece.eat_all(re!(
            r"\b(?:(?:into|in|as|to form|forming|form) )?(?:one|a single|a)(?: single| connected| linked)? (?:network|system|web|grid)\b"
        )) > 0;
        joining |= piece.eat_all(re!(
            r"\b(?:every|any|each) [a-z]+ (?:can |could |may |is able to )?(?:reach|reaches|get to|be reached from|is (?:joined|linked|connected) to)(?: every| any| each)? other(?: one| [a-z]+)?\b|\b(?:get |go |travel |pass )?from (?:any|every|each) [a-z]+ to (?:any|every|each) other(?: one| [a-z]+)?\b|\b(?:links?|joins?|connects?|linking|joining|connecting) (?:all|every one of)(?: of)?(?: the)?\b|\ball(?: of)?(?: the)? (?:[a-z]+ ){1,3}(?:are|is|be|get) (?:joined|linked|connected)\b|\b(?:joined|linked|connected)(?: up)?(?: together)?\b|\b(?:connect|join|link)(?: up)?\b"
        )) > 0;
        piece.eat_all(re!(
            r"\b(?:possibly |perhaps |maybe |whether directly or |directly or )?(?:by way of|via|through|passing through|going through|by passing through|indirectly through) (?:others|(?:other|another|some other|intermediate) [a-z]+)\b|\bif (?:need be|necessary|needed|required)\b|\bdirectly or indirectly\b"
        ));
        // Links that must be part of the answer whatever else is chosen.
        let named = named_links(
            piece,
            &graph,
            re!(r"\b(?:the )?([a-z][a-z0-9']*)-([a-z][a-z0-9']*)\b"),
        )?;
        if !named.is_empty() {
            let forced = piece.eat_all(re!(
                r"\b(?:must|has to|have to|is to|needs to|shall|will)(?: definitely| certainly)? be (?:laid|built|included|used|installed|made|chosen|dug|constructed|kept|part of (?:the|any) [a-z]+)\b|\b(?:(?:has|have|had) (?:already )?(?:been )?|is |was |already )?(?:promised|agreed|guaranteed|committed|compulsory|mandatory|obligatory)\b|\binsists?(?: on| that)?\b|\b(?:requires?|demands?) that\b|\bbe (?:laid|built|included|installed|constructed|dug)\b|\bno matter what(?: else)?(?: is (?:chosen|built|laid|picked))?\b|\bwhatever else(?: is| gets| may be)?(?: chosen| built| laid| picked| selected| decided)?\b|\bin any case\b|\bregardless\b|\bcome what may\b"
            ));
            if forced == 0 {
                return None;
            }
            for (link, _) in named {
                if musts.contains(&link) {
                    return None;
                }
                musts.push(link);
            }
        }
        piece.eat_all(re!(
            r"\b(?:that )?(?:includes?|including|contains?|containing|uses?|using) (?:that|this|the promised|the required) one\b"
        ));
        // What is asked for: the least total cost.
        let found = piece.eat_all(re!(
            r"\b(?:the )?(?:lowest|least|smallest|minimum|minimal|cheapest)(?: possible)?(?: total| overall| combined)? (?:cost|price|outlay|spend|expense|bill|budget|sum|total)\b"
        ));
        goals += found;
        if found > 0 {
            let heads = piece.eat_all(re!(
                r"\b(?:what(?:'s| is| will be| would be)|find|give|determine|compute|calculate|work out|state|report|tell me)\b"
            ));
            if heads != 1 {
                return None;
            }
        }
        piece.eat_all(re!(r"\b(?:total )?costs?\b|\bprices?\b"));
        units.extend(units_after_in(piece));
    }
    if !joining || goals != 1 {
        return None;
    }
    tally(&mut pieces, &graph)?;
    #[rustfmt::skip]
    const ALLOW: &[&str] = &[
        "only", "all", "every", "each", "any", "other", "can", "may", "must", "whole", "need",
        "allowed", "permitted",
    ];
    let unit = units.first();
    if !units.iter().all(|other| unit == Some(other))
        || !matches!(answer, Some(Reply::Digits))
        || pieces
            .iter()
            .any(|piece| !piece.clean(ALLOW) || piece.mentions(&graph.places))
    {
        return None;
    }
    let mut parent: Vec<usize> = (0..graph.places.len()).collect();
    let mut total: u64 = 0;
    let mut joins = 0;
    // Promised links come first; the rest are taken cheapest first.
    let promised = musts.len();
    let mut order = musts;
    let mut rest: Vec<usize> = (0..graph.links.len())
        .filter(|at| !order.contains(at))
        .collect();
    rest.sort_by_key(|at| graph.links.get(*at).map(|link| link.2));
    order.extend(rest);
    for (rank, at) in order.into_iter().enumerate() {
        let &(a, b, cost) = graph.links.get(at)?;
        let (a, b) = (root(&mut parent, a)?, root(&mut parent, b)?);
        if a != b {
            *parent.get_mut(a)? = b;
            joins += 1;
        }
        if a != b || rank < promised {
            total = total.checked_add(cost)?;
        }
    }
    (joins + 1 == graph.places.len()).then(|| total.to_string())
}
