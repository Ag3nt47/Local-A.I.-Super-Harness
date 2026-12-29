//! Networks of named places: the shortest route between two of them, and
//! the cheapest set of links that joins them all.
use super::{
    agree, assign, count, denied, entries, names, object, once, same_noun, wants_digits,
    wants_object, Sentence,
};

const MAX_PLACES: usize = 40;
const MAX_LINKS: usize = 200;

struct Graph {
    places: Vec<String>,
    links: Vec<(usize, usize, u64)>,
    unit: Option<String>,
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

// "Avon-Brook 7, Avon to Crag 12 km and Brook-Crag (4)": one two-way link
// per entry, each pair at most once.
fn graph(list: &str) -> Option<Graph> {
    let mut graph = Graph {
        places: Vec::new(),
        links: Vec::new(),
        unit: None,
    };
    let mut units = Vec::new();
    for entry in entries(list) {
        let found = re!(
            r"(?i)^([a-z][a-z0-9']*)(?: ?- ?| to )([a-z][a-z0-9']*):? \(?(\d{1,6})(?: ?([a-z]+))?\)?$"
        )
        .captures(entry)?;
        let (a, b) = (found.get(1)?.as_str(), found.get(2)?.as_str());
        let length: u64 = found.get(3)?.as_str().parse().ok()?;
        if length == 0 || graph.link(a, b).is_some() || graph.links.len() >= MAX_LINKS {
            return None;
        }
        let (a, b) = (graph.add_place(a)?, graph.add_place(b)?);
        if a == b {
            return None;
        }
        graph.links.push((a, b, length));
        units.push(found.get(4).map(|unit| unit.as_str()));
    }
    // Units are written on every entry or on none.
    let written = units.iter().flatten().count();
    if graph.links.is_empty() || !agree(&units) || (written != 0 && written != units.len()) {
        return None;
    }
    graph.unit = units.first().copied().flatten().map(str::to_string);
    Some(graph)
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

struct Network<'a> {
    graph: Graph,
    link_noun: &'a str,
}

// The sentence that lists the roads, e.g. "Eight villages are joined only
// by these two-way roads, with lengths in km: ...".
fn network(sentence: &str) -> Option<Network<'_>> {
    let (head, list) = sentence.split_once(": ")?;
    let found = re!(
        r"(?i)^(?P<n>[a-z]+|\d+) [a-z]+ are (?:joined|connected|linked)(?: together)?(?: only)? by (?:these|the following) (?:two-way |bidirectional )?(?P<links>[a-z]+)(?:,? (?:with |whose )?(?:lengths|distances)(?: are)?(?: given| shown)? in (?P<u>[a-z]+)| \((?:lengths|distances) in (?P<v>[a-z]+)\))?$"
    )
    .captures(head)
    .or_else(|| {
        re!(
            r"(?i)^(?:these|the following)(?: are the)?(?: only)? (?:two-way |bidirectional )?(?P<links>[a-z]+) (?:join|connect|link|joining|connecting|linking|between) (?P<n>[a-z]+|\d+) [a-z]+(?:,? (?:with |whose )?(?:lengths|distances)(?: are)?(?: given| shown)? in (?P<u>[a-z]+)| \((?:lengths|distances) in (?P<v>[a-z]+)\))?$"
        )
        .captures(head)
    })
    .or_else(|| {
        re!(
            r"(?i)^(?:(?P<n>[a-z]+|\d+) )?[a-z]+ (?P<names>[a-z][a-z0-9']*(?:, [a-z][a-z0-9']*)*,? and [a-z][a-z0-9']*) are (?:joined|connected|linked)(?: together)?(?: only)? by (?:two-way |bidirectional )?(?P<links>[a-z]+),? (?:with|of|that have|which have) (?:these|the following) (?:lengths|distances)(?: in (?P<u>[a-z]+))?$"
        )
        .captures(head)
    })
    .or_else(|| {
        re!(
            r"(?i)^the (?:two-way |bidirectional )?(?P<links>[a-z]+) (?:between|joining|linking|connecting) (?:the )?(?P<n>[a-z]+|\d+) [a-z]+ have (?:these|the following) (?:lengths|distances)(?: in (?P<u>[a-z]+))?$"
        )
        .captures(head)
    })
    .or_else(|| {
        re!(
            r"(?i)^(?:an?|the) (?:[a-z]+ )?(?:network|map) (?:has|shows|contains|consists of|is made up of) (?:these|the following) (?:two-way |bidirectional )?(?P<links>[a-z]+)(?:,? (?:with |whose )?(?:lengths|distances)(?: are)?(?: given| shown)? in (?P<u>[a-z]+)| \((?:lengths|distances) in (?P<v>[a-z]+)\))?$"
        )
        .captures(head)
    })?;
    let mut graph = graph(list)?;
    let unit = found
        .name("u")
        .or(found.name("v"))
        .map(|unit| unit.as_str());
    if !agree(&[unit, graph.unit.as_deref()]) {
        return None;
    }
    if let Some(stated) = found.name("n") {
        if count(stated.as_str())? != graph.places.len() {
            return None;
        }
    }
    if let Some(listed) = found.name("names") {
        let listed = names(listed.as_str())?;
        let known = listed.iter().all(|name| graph.place(name).is_some());
        if listed.len() != graph.places.len() || !known {
            return None;
        }
    }
    if let Some(unit) = unit {
        graph.unit = Some(unit.to_string());
    }
    Some(Network {
        graph,
        link_noun: found.name("links")?.as_str(),
    })
}

struct Ask<'a> {
    from: &'a str,
    to: &'a str,
    unit: Option<&'a str>,
    /// The two halves of a question that asks for both lengths.
    parts: Option<[&'a str; 2]>,
    closed: Option<(&'a str, &'a str)>,
    link_nouns: Vec<&'a str>,
}

fn question(sentence: &str) -> Option<Ask<'_>> {
    let found = re!(
        r"(?i)^(?:(?:what is the (?:total )?(?:length|distance)(?: in ([a-z]+))? of|how (?:long|far)(?: in ([a-z]+))? is|how many ([a-z]+)(?: long)? is) the shortest(?: possible)? (?:route|path|way|journey|trip)|what is the shortest(?: possible)? distance) from ([a-z][a-z0-9']*) to ([a-z][a-z0-9']*?)(?:,? in ([a-z]+))?((?:,| when| if| while| once| after) .*)?$"
    )
    .captures(sentence)?;
    let units = [1, 2, 3, 6].map(|group| found.get(group).map(|unit| unit.as_str()));
    if !agree(&units) {
        return None;
    }
    let mut ask = Ask {
        from: found.get(4)?.as_str(),
        to: found.get(5)?.as_str(),
        unit: units.into_iter().flatten().next(),
        parts: None,
        closed: None,
        link_nouns: Vec::new(),
    };
    let Some(rest) = found.get(7) else {
        return Some(ask);
    };
    let tail = re!(
        r"(?i)^(?:,? (?:when|if|while) (?:(?:every|each) ([a-z]+) is|all(?: of)?(?: the)? ([a-z]+) are) open)?(?:(,? and what is (?:it|that|that length|that distance|the length|the distance)(?: on a day)?)? (?:when|if|once|after) the ([a-z][a-z0-9']*)(?: ?- ?| to )([a-z][a-z0-9']*) ([a-z]+) is (?:closed|blocked|shut))?$"
    )
    .captures(rest.as_str())?;
    ask.link_nouns = [1, 2, 6]
        .into_iter()
        .filter_map(|group| tail.get(group).map(|noun| noun.as_str()))
        .collect();
    if let (Some(a), Some(b)) = (tail.get(4), tail.get(5)) {
        ask.closed = Some((a.as_str(), b.as_str()));
    }
    if let Some(second) = tail.get(3) {
        let cut = rest.start().checked_add(second.start())?;
        ask.parts = Some([sentence.get(..cut)?, sentence.get(cut..)?]);
    }
    Some(ask)
}

// "The Dell-Eyam road is closed." stated as a fact rather than asked about.
fn closure(sentence: &str) -> Option<(&str, &str, &str)> {
    let found = re!(
        r"(?i)^(?:today,? )?the ([a-z][a-z0-9']*)(?: ?- ?| to )([a-z][a-z0-9']*) ([a-z]+) is (?:closed|blocked|shut)(?: today| for repairs)?$"
    )
    .captures(sentence)?;
    Some((
        found.get(1)?.as_str(),
        found.get(2)?.as_str(),
        found.get(3)?.as_str(),
    ))
}

pub(super) fn shortest(sentences: &[Sentence]) -> Option<String> {
    let (mut net, mut ask, mut keys, mut shut) = (None, None, None, None);
    let mut digits = None;
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            once(&mut ask, question(text)?)?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(found) = wants_object(text) {
            once(&mut keys, found)?;
        } else if let Some(found) = closure(text) {
            once(&mut shut, found)?;
        } else {
            once(&mut net, network(text)?)?;
        }
    }
    let (net, ask) = (net?, ask?);
    let graph = &net.graph;
    let mut link_nouns = ask.link_nouns.clone();
    link_nouns.extend(shut.map(|(_, _, noun)| noun));
    if !link_nouns.iter().all(|noun| same_noun(noun, net.link_noun))
        || !agree(&[ask.unit, graph.unit.as_deref()])
        // A unit in the question must be the one the lengths were given in.
        || (ask.unit.is_some() && graph.unit.is_none())
    {
        return None;
    }
    let (from, to) = (graph.place(ask.from)?, graph.place(ask.to)?);
    if from == to {
        return None;
    }
    if let Some(parts) = ask.parts {
        // Both lengths are asked for, so the reply names them by key.
        if digits.is_some() || shut.is_some() {
            return None;
        }
        let keys = keys?;
        let order = assign(
            &keys,
            parts,
            [
                &["open", "all", "normal", "usual", "before", "first"],
                &["closed", "blocked", "shut", "after", "detour", "second"],
            ],
        )?;
        let (a, b) = ask.closed?;
        let values = [
            distance(graph, from, to, None)?,
            distance(graph, from, to, Some(graph.link(a, b)?))?,
        ];
        let pairs: Vec<(&str, u64)> = keys
            .iter()
            .zip(order)
            .filter_map(|(key, part)| Some((key.as_str(), *values.get(part)?)))
            .collect();
        return object(&pairs);
    }
    if keys.is_some() || (ask.closed.is_some() && shut.is_some()) {
        return None;
    }
    // A stated closure and "when every road is open" would contradict.
    if shut.is_some() && !ask.link_nouns.is_empty() {
        return None;
    }
    digits?;
    let skip = match ask.closed.or(shut.map(|(a, b, _)| (a, b))) {
        Some((a, b)) => Some(graph.link(a, b)?),
        None => None,
    };
    Some(distance(graph, from, to, skip)?.to_string())
}

struct Plan<'a> {
    stated: usize,
    listed: Option<Vec<&'a str>>,
    link_noun: &'a str,
}

// "Seven farms - Ash, ... and Gorse - are to be joined into one network by
// cables, so that every farm can reach every other, ...".
fn plan(sentence: &str) -> Option<Plan<'_>> {
    let found = re!(
        r"(?i)^(?P<n>[a-z]+|\d+) [a-z]+(?: - (?P<a>[^-:()]+) -|: (?P<b>[^-:()]+?),?| \((?P<c>[^-:()]+)\)|, (?P<d>[^-:()]+?),)? (?:are to|must|need to|have to|should|will) be (?:joined|connected|linked)(?: together| up)? (?:into|in|to form) (?:one|a single|a)(?: connected)? network (?:by|with|using) (?P<links>[a-z]+)(?:,? so that every [a-z]+ can reach every other(?: one| [a-z]+)?(?:,? (?:possibly|perhaps|if need be) (?:by way of|via|through) (?:other|another) [a-z]+)?)?$"
    )
    .captures(sentence)
    .or_else(|| {
        re!(
            r"(?i)^(?:an? (?:[a-z]+ ){0,2}[a-z]+|we|they) (?:wants?|needs?|plans?|wishes|intends|has|have|must|is|are)(?: to)? (?:connect|join|link)(?: up)? (?P<n>[a-z]+|\d+) [a-z]+(?: - (?P<a>[^-:()]+) -| \((?P<c>[^-:()]+)\))? (?:with|by|using) (?P<links>[a-z]+)(?:,? so that every [a-z]+ can reach every other(?: one| [a-z]+)?(?:,? (?:possibly|perhaps|if need be) (?:by way of|via|through) (?:other|another) [a-z]+)?)?$"
        )
        .captures(sentence)
    })?;
    if denied(sentence) {
        return None;
    }
    let listed = ["a", "b", "c", "d"]
        .into_iter()
        .find_map(|group| found.name(group));
    Some(Plan {
        stated: count(found.name("n")?.as_str())?,
        listed: match listed {
            Some(list) => Some(names(list.as_str())?),
            None => None,
        },
        link_noun: found.name("links")?.as_str(),
    })
}

// "Cables can be laid only along these routes, at these costs in thousands
// of crowns: ...". Returns the links, their noun and the cost unit.
fn offers(sentence: &str) -> Option<(Graph, &str, &str)> {
    let (head, list) = sentence.split_once(": ")?;
    let found = re!(
        r"(?i)^(?:([a-z]+) (?:can|may)(?: only)? be (?:laid|built|run|dug|installed|placed)(?: only)? (?:along|on|over|between) (?:these|the following) (?:routes|pairs|lines|paths),? (?:at|with) (?:these|the following) costs,? in ([a-z]+(?: of [a-z]+)?)|the (?:only )?(?:possible|available|allowed) ([a-z]+)(?: and their costs|,? with(?: their)? costs),? in ([a-z]+(?: of [a-z]+)?),? are)$"
    )
    .captures(head)?;
    let noun = found.get(1).or(found.get(3))?.as_str();
    let unit = found.get(2).or(found.get(4))?.as_str();
    let graph = graph(list)?;
    // A unit written on the entries would need a compound-unit comparison.
    graph.unit.is_none().then_some((graph, noun, unit))
}

// "The Ash-Birch cable has been promised and must be laid whatever else is
// chosen." Its cost still counts.
fn forced(sentence: &str) -> Option<(&str, &str, &str)> {
    let found = re!(
        r"(?i)^the ([a-z][a-z0-9']*) ?- ?([a-z][a-z0-9']*) ([a-z]+) (?:has (?:already )?been promised and )?(?:must|has to) be (?:laid|built|included|used|installed|part of the network)(?:,? (?:whatever else is chosen|in any case|no matter what|regardless))?$"
    )
    .captures(sentence)?;
    Some((
        found.get(1)?.as_str(),
        found.get(2)?.as_str(),
        found.get(3)?.as_str(),
    ))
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
    let (mut plan_, mut offer, mut asked, mut digits) = (None, None, None, None);
    let mut musts = Vec::new();
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            let found = re!(
                r"(?i)^what is the (?:lowest|least|smallest|minimum|cheapest)(?: possible)?(?: total)? cost(?: of (?:the|such a|this|the whole|the complete) network| of (?:connecting|joining|linking) (?:them all|all of them|(?:all )?(?:the )?(?:(?P<n>[a-z]+|\d+) )?[a-z]+)| (?:needed |required )?to (?:connect|join|link) (?:them all|all of them|(?:all )?(?:the )?(?:(?P<m>[a-z]+|\d+) )?[a-z]+))?(?:,? in (?P<u>[a-z]+(?: of [a-z]+)?))?$"
            )
            .captures(text)?;
            let places = found.name("n").or(found.name("m"));
            once(
                &mut asked,
                (
                    found.name("u").map(|unit| unit.as_str()),
                    places.and_then(|word| count(word.as_str())),
                ),
            )?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(found) = forced(text) {
            musts.push(found);
        } else if let Some(found) = plan(text) {
            once(&mut plan_, found)?;
        } else {
            once(&mut offer, offers(text)?)?;
        }
    }
    let (plan, (graph, noun, unit), (asked_unit, asked_places)) = (plan_?, offer?, asked?);
    digits?;
    // The cost list may call the links by a general word.
    let general = ["links", "connections", "routes", "lines"];
    let named =
        same_noun(noun, plan.link_noun) || general.contains(&noun.to_ascii_lowercase().as_str());
    if !named
        || asked_unit.is_some_and(|asked| !asked.eq_ignore_ascii_case(unit))
        || asked_places.is_some_and(|asked| asked != plan.stated)
        || plan.stated != graph.places.len()
    {
        return None;
    }
    let plan_noun = plan.link_noun;
    if let Some(listed) = plan.listed {
        // A listed place with no link could never be reached.
        let known = listed.iter().all(|name| graph.place(name).is_some());
        if listed.len() != plan.stated || !known {
            return None;
        }
    }
    let mut parent: Vec<usize> = (0..graph.places.len()).collect();
    let mut total: u64 = 0;
    let mut joins = 0;
    // Promised links come first; the rest are taken cheapest first.
    let mut order = Vec::new();
    for (a, b, link_noun) in musts {
        let at = graph.link(a, b)?;
        if !same_noun(link_noun, plan_noun) || order.contains(&at) {
            return None;
        }
        order.push(at);
    }
    let promised = order.len();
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
