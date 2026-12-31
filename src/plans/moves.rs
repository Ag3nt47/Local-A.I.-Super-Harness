//! Step puzzles read from any layout: counting the routes across a grid
//! with closed points, and the fewest moves to measure water with jugs.
use super::algos::{jug_moves, lattice_paths};
use super::asked::{unsure, wants, Asks, LEAD, LEAST};
use super::page::{measured, one_unit, sound, words, Form, Page, Rules};
use crate::harness::pattern::Regex;
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Start,
    End,
    Shut,
}

/// Wording that closes a point to the walker.
fn shut_cue() -> &'static Regex {
    re!([concat!(
        r"\b(?:closed|blocked|forbidden|banned|barred|walls?|walled|holes?|obstacles?|obstructed",
        r"|unusable|impassable|prohibited|off[- ]limits|out of bounds|no-go|flooded|broken|missing",
        r"|removed|dug up|fenced|mined|pits?|traps?|unavailable|unsafe|sealed|locked|occupied|hazards?",
        r"|mines?|illegal|avoid\w*|exclud\w*|taped off|steers? clear|keeps? clear|refus\w*|not allowed",
        r"|not permitted|(?:can't|cannot|can not|must not|mustn't|may not|never|not|won't|shouldn't",
        r"|should not) (?:\w+ ){0,3}(?:step|land|stand|enter|pass|go|use|visit|touch|cross|walk|drive",
        r"|move|be|stop|tread|occup|include|place|run|hop)\w*|(?:keep|keeps|keeping|stay|stays|staying",
        r"|steer|steers|steering) (?:away|off|clear))\b",
    ),])
}

/// The role the words before a point give it: a closing word close by,
/// else the last word of setting out or arriving.
fn role_before(lead: &str) -> Option<Role> {
    let all = words(lead, 0);
    let near = all
        .get(all.len().saturating_sub(7))
        .map_or(0, |(at, _)| *at);
    if shut_cue().is_match(lead.get(near..).unwrap_or("")) {
        return Some(Role::Shut);
    }
    // "from" and "to" count only right before the point: "has to pass
    // (2,1)" names no end.
    const PLACE: &str = r"(?: the| its| my| our)?(?: (?:far|opposite|top|upper|top-right|final|end|goal|target|lattice|grid|street))?(?: (?:point|corner|intersection|cell|square|node|position|spot|coordinates?|junction|crossing|location|vertex|dot|place))?(?: [a-z]\b)?(?: at| is)?\s*$";
    let start = re!([concat!(
        r"\b(?:starts?|started|starting|begins?|beginning|leaves?|leaving|departs?|departing|sits",
        r"|stands|placed|entrance|(?:is|waits|lives|parked|located) (?:at|on|in))\b",
    ),]);
    let end = re!(
        r"\b(?:reach\w*|finish\w*|ends?|ending|arriv\w*|destination|goal|target|exit|towards?|until)\b"
    );
    let from = re!(&format!(r"\bfrom{PLACE}"));
    let to = re!(&format!(r"\b(?:to|onto|into){PLACE}"));
    if from.is_match(lead) {
        return Some(Role::Start);
    }
    if to.is_match(lead) {
        return Some(Role::End);
    }
    let last = |pattern: &Regex| pattern.find_iter(lead).last().map(|m| m.start());
    match (last(start), last(end)) {
        (Some(a), Some(b)) if a > b => Some(Role::Start),
        (Some(_), None) => Some(Role::Start),
        (_, Some(_)) => Some(Role::End),
        (None, None) => None,
    }
}

/// The role the words after a point give it, as in "(1,2) and (3,3) are
/// closed" or "(0,0) is the start".
fn role_after(tail: &str) -> Option<Role> {
    let all = words(tail, 0);
    let near = all.get(8).map_or(tail.len(), |(at, _)| *at);
    let tail = tail.get(..near).unwrap_or("");
    if shut_cue().is_match(tail) {
        return Some(Role::Shut);
    }
    if re!([
        concat!(
            r"^\s*(?:is|as|being|marks|-|:)? ?(?:the |my |our |its |where [a-z]+ )?(?:start\w*|begin\w*",
            r"|origin|entrance|home)\b",
        ),
    ]).is_match(tail) {
        return Some(Role::Start);
    }
    if re!([concat!(
        r"^\s*(?:is|as|being|marks|-|:)? ?(?:the |my |our |its |where [a-z]+ )?(?:finish\w*|ends?",
        r"|ending|goal|target|destination|exit)\b",
    ),])
    .is_match(tail)
    {
        return Some(Role::End);
    }
    None
}

/// Every point with its role. All points are crossed out.
fn points(page: &mut Page) -> Option<Vec<(Role, (usize, usize))>> {
    let found: Vec<(Range<usize>, (usize, usize))> = re!(r"\((\d{1,2}), ?(\d{1,2})\)")
        .captures_iter(page.low())
        .filter_map(|found| {
            let x = found.get(1)?.as_str().parse().ok()?;
            let y = found.get(2)?.as_str().parse().ok()?;
            Some((found.get(0)?.range(), (x, y)))
        })
        .collect();
    if found.len() < 2 || found.len() > 40 {
        return None;
    }
    let joiner = re!(r"^\s*(?:,|and|or|, and|, or|&|\|)?\s*$");
    let mut roles: Vec<Option<Role>> = Vec::new();
    for (index, (span, _)) in found.iter().enumerate() {
        let sentence = page.sentence(span.start);
        let before = index
            .checked_sub(1)
            .and_then(|at| found.get(at))
            .map(|(span, _)| span.end)
            .filter(|end| *end >= sentence.start);
        let lead = page.seen_in(before.unwrap_or(sentence.start)..span.start);
        // A point listed after another shares its role.
        if before.is_some() && joiner.is_match(lead) {
            roles.push(roles.last().copied().flatten());
            continue;
        }
        // Only the clause the point stands in says what it is.
        let clause = lead
            .rfind([',', ';'])
            .or_else(|| lead.rfind(" and ").map(|at| at + 4))
            .or_else(|| lead.rfind(" but ").map(|at| at + 4))
            .map_or(lead, |at| lead.get(at + 1..).unwrap_or(""));
        roles.push(role_before(clause));
    }
    // Second pass: a run without a role takes it from what follows.
    let mut index = 0;
    while index < found.len() {
        if roles.get(index).copied().flatten().is_some() {
            index += 1;
            continue;
        }
        let mut last = index;
        while roles.get(last + 1).is_some_and(|role| role.is_none()) && {
            let (here, next) = (found.get(last)?, found.get(last + 1)?);
            joiner.is_match(page.seen_in(here.0.end..next.0.start))
        } {
            last += 1;
        }
        let end = found.get(last)?.0.end;
        let sentence = page.sentence(end);
        let stop = found
            .get(last + 1)
            .map_or(sentence.end, |(span, _)| span.start.min(sentence.end));
        // Points that are neither end are closed ones when the text about
        // them keeps the walker away from something.
        let role = role_after(page.seen_in(end..stop.max(end))).or_else(|| {
            // The next sentence speaks of them only if it names no others.
            let next = page.sentence((sentence.end + 1).min(page.seen().len()));
            let next = page.seen_in(next.start.max(sentence.end)..next.end.max(sentence.end));
            let points = re!(r"\(\d").is_match(next);
            let kept = shut_cue().is_match(page.seen_in(sentence))
                || (!points && shut_cue().is_match(next));
            kept.then_some(Role::Shut)
        })?;
        for slot in roles.iter_mut().skip(index).take(last + 1 - index) {
            *slot = Some(role);
        }
        index = last + 1;
    }
    let mut out = Vec::new();
    for ((span, point), role) in found.into_iter().zip(roles) {
        page.cross(span);
        out.push((role?, point));
    }
    Some(out)
}

/// Whether the steps are exactly one to the right or one up. A direction
/// the other way may only be named to rule it out.
fn unit_steps(page: &mut Page, vectors: bool) -> bool {
    // A spelt-out step must agree with the direction named before it.
    let way = re!(r"\b(?:(up|upwards?|north|northwards?)|right|rightwards?|east|eastwards?)\b");
    for (spec, upward) in [
        (re!(r"\(x ?\+ ?1, ?y\)"), false),
        (re!(r"\(x, ?y ?\+ ?1\)"), true),
    ] {
        let low = page.low();
        let clash = spec.find_iter(low).any(|found| {
            let from = page.sentence(found.start()).start;
            let before = low.get(from..found.start()).unwrap_or("");
            way.captures_iter(before)
                .last()
                .is_some_and(|named| named.get(1).is_some() != upward)
        });
        if clash {
            return false;
        }
    }
    // Only these three forms say "one right or one up".
    page.eat(re!(r"\b(?:on |a sheet of )?squared paper\b"));
    page.eat(re!(r"\bdoubl(?:e|es|ing) back\b"));
    let mut right = page.eat(re!(r"\(x ?\+ ?1, ?y\)")) > 0 || vectors;
    let mut up = page.eat(re!(r"\(x, ?y ?\+ ?1\)")) > 0 || vectors;
    page.eat(re!(r"\(x, ?y\)"));
    if re!(r"\(x ?[,+-]").is_match(page.low()) {
        return false;
    }
    // "x goes up by 1" and "up to" name no direction.
    let seen = re!(r"\b(?:x|y|coordinate|goes) up by\b|\bup to\b")
        .replace_all(page.seen(), "# ## ##")
        .to_string();
    let denied = |at: usize| {
        let before = seen.get(..at).unwrap_or("");
        let clause = before
            .rfind([',', ';', ':', '(', '.'])
            .map_or(before, |cut| before.get(cut..).unwrap_or(""));
        let clause = clause
            .rfind(" only ")
            .map_or(clause, |cut| clause.get(cut..).unwrap_or(""));
        let clause = clause
            .rfind(" but ")
            .map_or(clause, |cut| clause.get(cut..).unwrap_or(""));
        re!(r"\b(?:no|not|never|cannot|without|neither|nor)\b|n't\b").is_match(clause)
    };
    for found in re!(r"\b(?:right|rightwards?|east|eastwards?|x)\b").find_iter(&seen) {
        if denied(found.start()) {
            return false;
        }
        right = true;
    }
    for found in re!(r"\b(?:up|upwards?|north|northwards?|y|(?:point|square|cell|crossing|one|directly|just|immediately) above)\b").find_iter(&seen) {
        if denied(found.start()) {
            return false;
        }
        up = true;
    }
    let other = re!([concat!(
        r"\b(?:left|leftwards?|west\w*|down|downwards?|south\w*|diagonal\w*|back|backwards?|decreas\w*",
        r"|reduc\w*|revers\w*|retrac\w*|revisit\w*|return\w*|both)\b",
    ),]);
    if other.find_iter(&seen).any(|found| !denied(found.start())) {
        return false;
    }
    page.eat(re!([
        r"\b(?:by|adds?|adding|plus|of|exactly) 1\b|\+ ?1\b",
        r"\b1 (?:step|block|unit|square|cell|space|point|place)s?\b",
        r"\b1 (?:up|right|east|north|to the (?:right|east|north))\b|\b1 to (?:x|y|its|the)\b",
    ]));
    right && up
}

const ROUTE: &str =
    r"(?:ways?|routes?|paths?|walks?|trips?|journeys?|lines?|sequences?|itineraries)";

/// The ways of asking how many routes there are.
fn crossings<'a>() -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "^(?:in |by )?how many (?:(?:different|distinct|such|possible|shortest|separate|allowed|permitted|valid|legal|admissible) )*{route}\\b",
                "|{lead} (?:total )?number of (?:(?:different|distinct|such|possible|shortest|separate|allowed|permitted|valid|legal|admissible) )*{route}\\b",
                "|^count (?:all )?(?:the |its |her |his )?(?:(?:different|distinct|such|possible|shortest|allowed|permitted|valid|legal|admissible) )*{route}\\b",
            ),
            lead = LEAD,
            route = ROUTE,
        )),
        tail: re!(&format!(
            concat!(
                r"^(?:take|takes|taken|make|made|follow|followed|go|goes|going|get|reach|reaches|travel|walk|move|moving",
                r"|drawn|draw|complete|completed|avoid|avoids|avoiding|along|grid|lines|there|different|distinct",
                r"|keep|keeps|clear|open|right|up|north|east|steps|allowed|possible|under|rules|by|use|used",
                r"|choose|do|not|without|step|stepping|cannot|{route})$",
            ),
            route = ROUTE,
        )),
        best: re!(&format!(r"^(?:{ROUTE}|number)$")),
        counts: &|noun| re!(&format!("^{ROUTE}$")).is_match(noun),
        done: false,
        says: re!(r"^(?:#|total)$"),
    }
}

/// Whether some points are closed only together: "not through both (1,1) and
/// (2,2)" bars a route that calls at the two, not at either.
fn jointly(page: &Page) -> bool {
    re!([concat!(
        r"\b(?:not|never|cannot|no|n't|without|avoids?|avoiding|forbidden|refuses?)\b[^.;]{0,60}\b(?:both|all|either all",
        r"|more than one|the two|the pair)\b(?: of)?(?: (?:the|these|those))?(?: [a-z]+)? ?\(\d",
    ),
    r"\)[^.;(]{0,30}\b(?:together|in the same|on the same|on one)\b",
    r"\b(?:not|never|n't|cannot)\b[^.;]{0,40}\b(?:both|all) of (?:them|these|those)\b",
    ]).is_match(page.seen())
}

pub(super) fn lattice(mut page: Page, form: Form) -> Option<String> {
    if re!([
        concat!(
            r"\b(?:not|no longer|never|isn't|aren't) (?:\w+ )?(?:closed|blocked|forbidden|banned|barred",
            r"|obstructed|off[- ]limits|prohibited)\b",
        ),
    ]).is_match(page.seen()) {
        return None;
    }
    // "It must not pass between the points" shuts something else.
    if re!(r"\b(?:pass|passes|passing|go|goes|going|cross|crosses) between\b").is_match(page.seen())
    {
        return None;
    }
    let shutting =
        re!(r"\b(?:closed|blocked|flooded|shut|forbidden|barred|impassable|unusable|off)\b");
    if jointly(&page) || unsure(&page, shutting) || !wants(&page, &crossings()) {
        return None;
    }
    // What must be done to a point may only be reaching or avoiding it.
    let must = re!(r"\b(?:must|has to|have to|needs? to|required to|obliged to|got to)\b");
    let seen = page.seen().to_string();
    for found in must.find_iter(&seen) {
        let next: Vec<&str> = words(seen.get(found.end()..).unwrap_or(""), 0)
            .into_iter()
            .take(4)
            .map(|(_, word)| word)
            .collect();
        let no = next
            .iter()
            .any(|word| ["not", "never", "avoid", "avoided"].contains(word));
        #[rustfmt::skip]
        let calls = next.iter().any(|word| {
            [
                "entered", "visited", "passed", "crossed", "touched", "included", "used", "collected",
                "pass", "visit", "cross", "touch", "include", "use", "collect", "call", "stop",
                "through", "via", "enter",
            ]
            .contains(word)
        });
        if calls && !no {
            return None;
        }
    }
    // The two steps may be written as points; they are not places.
    let vectors = page
        .take(re!(
            r"\bsteps? (?:of |are |is |= ?|: ?|by )*\(1, ?0\) (?:and|or) \(0, ?1\)"
        ))
        .is_some();
    let all = points(&mut page)?;
    let of = |role: Role| -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (_, point) in all.iter().filter(|(other, _)| *other == role) {
            if !out.contains(point) {
                out.push(*point);
            }
        }
        out
    };
    let (starts, ends, shut) = (of(Role::Start), of(Role::End), of(Role::Shut));
    let ([start], [end]) = (starts.as_slice(), ends.as_slice()) else {
        return None;
    };
    if !unit_steps(&mut page, vectors) {
        return None;
    }
    for (at, value, after) in page.counts() {
        let lead = page.low().get(..at).unwrap_or("").trim_end();
        let moving =
            re!(r"\b(?:moves?|moving|goes|go|going|steps?|jumps?|advances?|by|of)$").is_match(lead);
        let way = |word: &String| {
            ["right", "up", "east", "north", "at", "each", "per", "times"].contains(&word.as_str())
        };
        let closed = value == shut.len() && !moving && !after.iter().any(way) && !measured(&after);
        let kinds = value == 2
            && after.first().is_some_and(|next| {
                [
                    "directions",
                    "kinds",
                    "types",
                    "options",
                    "choices",
                    "possibilities",
                    "sorts",
                ]
                .contains(&next.as_str())
            });
        if closed || kinds {
            page.cross_word(at);
        }
    }
    page.drop_labels();
    // A point is only closed by its coordinates.
    let vague = page.sentences().into_iter().any(|(span, _)| {
        let text = page.seen_in(span);
        shut_cue().is_match(text)
            && !re!(r"\(\d|\b(?:them|those|these|they|it|there|such|any|blocked cells|diagonal\w*|left|down\w*|back\w*|west|south)\b").is_match(text)
    });
    if vague {
        return None;
    }
    page.own(re!([
        r"\b(?:one|a|single) (?:unit|step|block|square|cell|point|space|turn|crossing|place)s?\b",
        concat!(
            r"\bany of (?:them|these|those|the (?:points|crossings|squares|cells|corners|intersections",
            r"|spots|places|positions)?)",
        ),
        r"\bno others?\b|\b(?:at|on) (?:every|each) (?:one|step|move)\b",
    ]));
    page.own(re!(
        r"\bto the (next) [a-z]+ (?:to the )?(?:right|up|east|north|above)\b|\bto the next [a-z]+ (?:to the )?(?:right|up|east|north|above) or (?:to )?the (next)\b"
    ));
    // With only steps right and up every route is as short as any other.
    page.eat(re!(
        r"\bshortest (?:possible )?(?:[a-z]+ )?(?:paths?|routes?|ways?)\b"
    ));
    let (wide, high) = (end.0.checked_sub(start.0)?, end.1.checked_sub(start.1)?);
    if shut.contains(start) || shut.contains(end) {
        return None;
    }
    // Closed points are moved with the start to the origin; those outside
    // the box of the trip cannot matter.
    let inside: Vec<(usize, usize)> = shut
        .iter()
        .filter_map(|(x, y)| Some((x.checked_sub(start.0)?, y.checked_sub(start.1)?)))
        .collect();
    let rules = Rules {
        asks: re!([
            concat!(
                r"\b(?:how many|number of|count)\b.*\b(?:ways?|routes?|paths?|walks?|trips?|journeys?",
                r"|sequences?|itineraries|options|possibilities|lines?)\b",
            ),
            r"\b(?:ways?|routes?|paths?|walks?|trips?|journeys?)\b.*\b(?:how many|number|count)\b",
            r"\(\d+, ?\d+\)",
        ]),
        deny: re!([
            r"\bkinds? of (?:moves?|steps?) (?:are|is) (?:not|never)\b|\bboth (?:be|are)\b",
            concat!(
                r"\b(?:shortest|longest|fewest|least|minimum|maximum|most|how long|length|how many (?:steps",
                r"|moves|blocks|squares|points|cells|turns)|(?:number of|fewest|most) (?:steps|moves|blocks",
                r"|turns|changes)|turns? (?:left|right|a corner)|(?:left|right) turns?|turning|probability",
                r"|chance|likely|random\w*|expected|must (?:pass|go|visit|stop|include|touch|call)|(?:has|have",
                r"|need|needs) to (?:pass|go through|visit|stop|call)|list (?:all|them|every|each|the (?:paths",
                r"|routes|ways))|required|via|modulo|mod|remainder|last digit|even|odd|prime|any number|as",
                r" many|rook|bishop|queen|king|knight|jump\w*|hop\w*|teleport\w*|wrap\w*|or more|at least|at",
                r" most|twice|only once|more than once|(?:only|just) one of|in a row|consecutive\w*",
                r"|alternat\w*|in pairs|mirror\w*|symmetr\w*|counts? as|counted as|regarded as|(?:above|below",
                r"|over|under|cross\w*|touch\w*) (?:the )?(?:line|diagonal)|cost|weight|toll|how much time",
                r"|minutes|seconds)\b",
            ),
        ]),
        plain: re!([
            r"^every step goes exactly ~ |^(?:moves?|steps?|rules?|start|goal)(?: are| is)?:",
            r"\b(?:right|east) or (?:one |# )?(?:[a-z]+ )?(?:up|north)\b|^(?:warehouse|grid)\b",
            r"\b(?:right|east|x)\b.*\bor (?:[#~] )?.*\b(?:up|upwards|north|y)\b",
            r"\b(?:no|are) ~ (?:instructions|moves|steps)\b",
            concat!(
                r"^(?:(?:the )?[a-z]+ )?(?:cannot|can't|can not|may not|may never|must not|must never|can",
                r" never) (?:be )?(?:cross|crossed|pass|passed|drive|stand|enter|entered|visit|visited|move",
                r"|moved|place|placed|used|step|land|go)(?: (?:through|on|onto|into|to))?(?: (?:them|those",
                r"|these|it|there))?$",
            ),
            concat!(
                r"^(?:(?:they|these|both|which|(?:the|these|those) [a-z]+) )?are (?:closed|blocked|flooded",
                r"|shut|forbidden|out of bounds)$",
            ),
            r"^each time either (?:east|right|north|up)$|^(?:she|he|it|they) keeps? clear of them$",
            r"^never a decrease$|^because those points are closed$|^~ at a time$|^each counted once$",
            r"^each turn an? [a-z]+\b",
        ]),
        known: re!([
            concat!(
                r"\b(?:paths?|routes?|walks?|ways) (?:[a-z]+ ){1,2}[#~][#~ or,]*? ((?:do|does|will|would) not",
                r"|don't|doesn't|won't) count\b",
            ),
            concat!(
                r"[#~][^.;]*?\b(<not>) (?:be |to )?(?:permitted|allowed|step|stand|enter|entered|pass|go|cross",
                r"|touch|use|used|land|visit|visited|walk|drive|through)",
            ),
            concat!(
                r"\b(<not>) (?:be |to )?(?:permitted|allowed|step|stand|enter|pass|go|cross|touch|use|land",
                r"|visit|walk|drive|move)\b[^.;]*?[#~]",
            ),
            r"\b(only) (?:knows|has|obeys|accepts|understands) [#~]",
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|wants to) (?:get|reach|arrive|go|travel|be ",
                r"(?:brought|moved|taken|steered)|walk|make it|move)\b[^.;]{0,30}[#~]",
            ),
            concat!(
                r"\b(can|may|must|has to)(?: (only|always))? (?:move|go|step|drive|walk|travel|be moved|be",
                r" made|make|crawl|hop|slide|roll)\b[^.;]{0,30}(?:[#~]|right|east|up|north)",
            ),
            concat!(
                r"\b(only|always|just) (?:(?:ever )?(?:moving|going|driving|walking|stepping|drives|moves|goes",
                r"|walks|steps|move|go|walk|step|drive|travels|travelling) )?(?:by )?(?:[#~]|one |right|east",
                r"|north|up|to the)",
            ),
            r"\b(only) [#~] (?:kinds|types|sorts|commands|moves)",
            concat!(
                r"#[^.;]*?\b(cannot|can't|can not|may not|must not|mustn't|must never|may never|can never",
                r"|should not|shouldn't|can no longer|may no longer)\b",
            ),
            concat!(
                r"\b(cannot|can't|can not|may not|must not|mustn't|must never|may never|can never|should not",
                r"|shouldn't|can no longer|may no longer)\b[^.;]*?#",
            ),
            concat!(
                r"\b(cannot|can't|may not|must not|must never) (?:step|go|stand|land|enter|walk|be)(?: (?:on",
                r"|onto|into|through|used|entered))? ?(?:there|them|those|these|used|entered|$)",
            ),
            r"#[^.;]*?\b(allowed|permitted|forbidden|prohibited|banned)\b",
            r"\b(allowed|permitted|forbidden|prohibited|banned|allow|refuses?)\b[^.;]*?#",
            concat!(
                r"\b(allowed|permitted|forbidden|prohibited|banned) (?:moves?|steps?|points?|cells?|squares?",
                r"|corners?)\b",
            ),
            r"\b(must|has to|should) be avoided\b|\b(must|has to) avoid\b",
            r"\b(only|always|just) (?:ever )?[a-z]+(?: by)? (?:[#~]|~|one |right|east|north|up\b)",
            concat!(
                r"\b(must never|must not|cannot|can't|may not|can never) (?:be|stand|land|end up) on an? ",
                r"(?:hole|wall|trap|pit|mine|closed|blocked)\b",
            ),
            r"[#~][^.;]*?\b(?:he|she|it|they) (must|may) not\b|\b(if) each (?:step|move)\b",
        ]),
        free: &["different"],
        licence: re!([
            r"step|land|stand|enter|pass|go |goes|going|use|visit|touch|cross|walk|allowed|left|down|west",
            r"south|diagonal|back|decreas|both|closed|blocked|forbidden|wall|them|those|these|other text",
            r"no other|else|drive|into|place|hop|run|move|keep|stay|clear|on an? (?:hole|wall|trap|pit)",
            r"holes",
        ]),
        names: &[],
    };
    if !matches!(form, Form::Digits) || !rules.asks.is_match(page.seen()) || !sound(&page, &rules) {
        return None;
    }
    Some(lattice_paths(wide, high, &inside)?.to_string())
}

/// Things water is kept in.
#[rustfmt::skip]
const VESSELS: &[&str] = &[
    "jug", "bucket", "can", "pot", "container", "bottle", "pail", "vessel", "jar", "tub",
    "flask", "pitcher", "kettle", "glass", "cup", "mug", "pan", "tank", "barrel", "bowl",
    "beaker", "carafe", "cask", "drum", "urn", "vase", "tin", "canister", "tumbler", "measure",
];

fn stem(word: &str) -> &str {
    word.strip_suffix('s').unwrap_or(word)
}

/// What the puzzle keeps its water in: the noun of "two empty churns" or
/// "an 8-litre churn", known or not.
fn vessels(page: &Page) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let two = re!(r"\b(?:two|three) (?:[a-z]+,? ){0,3}?([a-z]+s)\b");
    let sized = re!(r"\b\d+-[a-z]+ (?:empty |unmarked |plain )?([a-z]+)\b");
    let seen = page.seen();
    let known = re!(r"\b([a-z]+)\b").captures_iter(seen).filter(|found| {
        found
            .get(1)
            .is_some_and(|word| VESSELS.contains(&stem(word.as_str())))
    });
    // The noun is one that can be filled: "fill a churn", "a churn is emptied".
    let handled = re!(
        r"\b(?:fill\w*|empty\w*|pour\w*|tip\w*) (?:up |out |from )?(?:a|an|one|either|any|the|that) (?:whole )?([a-z]+)\b"
    );
    let done = re!(
        r"\b([a-z]+) (?:is|are|may be|can be|must be|being) (?:completely )?(?:filled|emptied|poured)\b"
    );
    let filled: Vec<&str> = handled
        .captures_iter(seen)
        .filter_map(|found| found.get(1).map(|word| word.as_str()))
        .chain(
            done.captures_iter(seen)
                .filter_map(|found| found.get(1).map(|word| stem(word.as_str()))),
        )
        .collect();
    for word in two
        .captures_iter(seen)
        .chain(sized.captures_iter(seen))
        .chain(known)
        .filter_map(|found| found.get(1))
    {
        let word = stem(word.as_str());
        if word.len() > 2
            && filled.contains(&word)
            && !["one", "two", "both"].contains(&word)
            && !out.iter().any(|have| have == word)
        {
            out.push(word.to_string());
        }
    }
    out
}

/// An amount of water as written.
struct Amount {
    value: usize,
    span: Range<usize>,
    unit: Option<String>,
    /// The words close before it and after it in its sentence.
    before: String,
    after: Vec<String>,
}

fn amounts(page: &Page) -> Vec<Amount> {
    let low = page.low();
    re!(
        r"\b(\d{1,3})\b(?:[- ]?(litres?|liters?|l|decilitres?|deciliters?|dl|gallons?|gal|pints?|quarts?|cups?|ml|millilitres?|milliliters?|cl|centilitres?|oz|ounces?|units?)\b)?"
    )
    .captures_iter(low)
    .filter_map(|found| {
        let span = found.get(0)?.range();
        let sentence = page.sentence(span.start);
        let lead: Vec<&str> = words(page.seen_in(sentence.start..span.start), 0)
            .into_iter()
            .map(|(_, word)| word)
            .collect();
        Some(Amount {
            value: found.get(1)?.as_str().parse().ok()?,
            unit: found.get(2).map(|m| {
                match stem(m.as_str()) {
                    "l" | "liter" => "litre",
                    "deciliter" | "decilitre" => "dl",
                    "milliliter" | "millilitre" => "ml",
                    "centilitre" => "cl",
                    "ounce" => "oz",
                    other => other,
                }
                .to_string()
            }),
            before: lead.get(lead.len().saturating_sub(5)..)?.join(" "),
            after: words(page.seen_in(span.end..sentence.end.max(span.end)), 0)
                .into_iter()
                .take(3)
                .map(|(_, word)| word.to_string())
                .collect(),
            span,
        })
    })
    .collect()
}

/// The capacities in the order given, the amount wanted, and where the
/// wanted amount is stated. Every amount is crossed out.
fn water(page: &mut Page, vessels: &[String]) -> Option<(Vec<usize>, usize, Vec<Range<usize>>)> {
    let found = amounts(page);
    let units: Vec<&String> = found
        .iter()
        .filter_map(|amount| amount.unit.as_ref())
        .collect();
    let unit = units.first()?;
    if units.iter().any(|other| other != unit) {
        return None;
    }
    let vessel = |word: &String| vessels.iter().any(|known| known == stem(word));
    // The wanted amount is the exact one.
    let exact =
        |amount: &Amount| re!(r"\b(?:exactly|precisely)(?: [a-z]+)?$").is_match(&amount.before);
    let goals: Vec<usize> = found
        .iter()
        .filter(|amount| exact(amount))
        .map(|amount| amount.value)
        .collect();
    let wanted = *goals.first()?;
    if goals.iter().any(|other| *other != wanted) {
        return None;
    }
    // All others are capacities, and are said to be: by a word of holding,
    // by the vessel they stand before, or by standing in the place where
    // the two are introduced.
    let mut sizes: Vec<usize> = Vec::new();
    let mut listed: Option<usize> = None;
    for amount in &found {
        if exact(amount) {
            continue;
        }
        let holds = re!([
            concat!(
                r"\b(?:hold\w*|volumes are|sizes are|and|capacit\w*|sizes?|volumes?|takes|taking|fits|of|for",
                r"|other|one|second|first|empty|unmarked|plain|an?|the|and|has|have|jug|contains?)$",
            ),
            r"^$",
        ]);
        let rest = re!(
            r"\b(?:only|just|already|left|remaining|contains?|poured|per|after|exceeds?|costs?|every)\b"
        );
        let named = amount.after.iter().take(2).any(vessel)
            || amount
                .after
                .first()
                .is_some_and(|next| next == "one" || next == "ones");
        let named = named
            || re!(r"([a-z]+)(?: (?:[a-z]|one|two|three))?$")
                .captures(&amount.before)
                .and_then(|found| found.get(1))
                .is_some_and(|word| vessel(&word.as_str().to_string()));
        // "hold 3, 7 and 10 litres": the later ones are as the first.
        let run = listed.is_some_and(|end| {
            re!(r"^(?:,|,? and) $").is_match(page.low().get(end..amount.span.start).unwrap_or("#"))
        });
        listed = Some(amount.span.end);
        if amount.value != wanted
            && !named
            && !run
            && (rest.is_match(&amount.before) || !holds.is_match(&amount.before))
        {
            return None;
        }
        // "14 any litres", "modulo 7": no amount of water as it stands.
        let torn = amount.unit.is_none()
            && (matches!(amount.after.as_slice(), [first, second, ..]
                if first.bytes().all(|b| b.is_ascii_lowercase()) && units.iter().any(|unit| *unit == stem(second)))
                || amount.value == wanted && !named);
        if torn {
            return None;
        }
        if amount.value == wanted && !named {
            continue;
        }
        if !sizes.contains(&amount.value) {
            sizes.push(amount.value);
        }
    }
    let goals = found
        .iter()
        .filter(|amount| amount.value == wanted && exact(amount))
        .map(|amount| amount.span.clone())
        .collect();
    for amount in &found {
        page.cross(amount.span.clone());
    }
    Some((sizes, wanted, goals))
}

/// Whether the text says that the jugs start empty: the word as a state,
/// not in a rule such as "until the first is empty" or "empty a jug".
fn starts_empty(seen: &str) -> bool {
    re!(r"\bempty\b|\bnothing in (?:them|either)\b").find_iter(seen).any(|found| {
        let from = seen
            .get(..found.start())
            .and_then(|lead| lead.rfind(['.', ';', ':', '\n', '(', '?']))
            .map_or(0, |at| at + 1);
        let before = seen.get(from..found.start()).unwrap_or("");
        let after = seen.get(found.end()..).unwrap_or("");
        let verb = re!(r"^ (?:out |up )?(?:a|an|one|the|either|any|it|its|everything|all|that|your|whichever|two)\b").is_match(after)
            || re!(r"\b(?:to|can|may|or|then|make)(?: [a-z]+)?\s*$").is_match(before) && !re!(r"\bto begin").is_match(after);
        let rule = re!(r"\b(?:until|till|when|once|whichever|stop\w*|as soon|if|not|makes?|making|is poured|runs?|becomes?)\b").is_match(before);
        !verb && !rule
    })
}

/// The ways of asking how many moves it takes.
fn effort<'a>() -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "{lead} {least}(?: possible)? (?:number|count) of (?P<noun>[a-z]+)\\b",
                "|{lead} {least} (?:moves|steps|actions|operations|turns|goes)\\b",
                "|^(?:in |after )?how (?:many|few) (?:moves|steps|actions|operations|turns|goes)\\b",
            ),
            lead = LEAD,
            least = LEAST,
        )),
        tail: re!(concat!(
            r"^(?:after|before|until|which|when|one|some|either|any|holds?|contains?|contain|hold|leaves?|leave|left",
            r"|take|takes|least|minimum|measure|measures|measuring|give|gives|end|having|water|make|makes",
            r"|into|by|does|~|there|inside|larger|smaller|bigger|largest|smallest|biggest|big|small",
            r"|litres?|liters?|pints?|gallons?|cups?|quarts?|units?|precisely|obtain|necessary|if|counts)$",
        )),
        best: re!(r"^(?:number|count)$"),
        counts: &|noun| re!(r"^(?:moves|steps|actions|operations|turns|goes)$").is_match(noun),
        done: false,
        says: re!(r"^(?:#|total)$"),
    }
}

/// Whether a move is allowed for one of the jugs alone: "pour from the
/// 3-litre jug into the other" says nothing of pouring back.
fn lopsided(page: &Page) -> bool {
    let named = re!([
        r"\b(?:fill|empty) (?:up )?(?:both|all)\b|\bneither (?:[a-z]+ ){0,2}(?:empty|full)\b",
        concat!(
            r"\b(?:fill|empty|pour|tip|transfer|decant|drain|refill|top up)(?:s|ing|ies|ying)?(?: (?:up|out|off|water|all",
            r"|from|only|just|everything|in|into|completely))* the (?:only )?(?:\d{1,3}[- ]?[a-z]+|first|second|third|former|latter|left|right",
            r"|left-hand|right-hand|big|small|large|bigger|smaller|larger|red|blue|green) ",
        ),
        concat!(
            r"\b(?:only|just) the \d{1,3}[- ][a-z]+ [a-z]+ (?:can|may)\b|\bthe \d{1,3}[- ][a-z]+ [a-z]+ ",
            r"(?:can|may|must|is|has to) (?:only|not|never|be (?:filled|emptied|poured))\b",
        ),
        r"\b\d{1,3}[- ][a-z]+ [a-z]+ (?:cannot|can't|may not|must not|can only|may only|is only)\b",
    ]);
    page.sentences()
        .into_iter()
        .any(|(span, question)| !question && named.is_match(page.seen_in(span)))
}

pub(super) fn jugs(mut page: Page, form: Form) -> Option<String> {
    let vessels = vessels(&page);
    page.drop_labels();
    let (sizes, wanted, goals) = water(&mut page, &vessels)?;
    // Three jugs are said to be three; a third size may be a slip.
    let three = re!(r"\b(?:three|3|third)\b").is_match(page.seen())
        || re!(r"\ban? \d+-[a-z]+ [a-z]+, an? \d+-[a-z]+ [a-z]+,? and an? \d+-")
            .is_match(page.seen());
    if !(2..=3).contains(&sizes.len())
        || (sizes.len() == 3 && !three)
        || vessels.is_empty()
        || !one_unit(&mut page)
    {
        return None;
    }
    if lopsided(&page) || !wants(&page, &effort()) {
        return None;
    }
    let vessel = |word: &str| vessels.iter().any(|known| known == stem(word));
    let seen = page.seen().to_string();
    // The three moves, where a pouring stops, and that the jugs start
    // empty must all be said.
    let fill = re!(r"\b(?:fill\w*|refill\w*)\b");
    let tip = re!([
        concat!(
            r"\b(?:empty|empties|emptying|tip|tips|tipping|drain|drains|draining|dump|dumps|dumping",
            r"|discard|discards|discarding) (?:out )?(?:a|an|one|the|either|any|it|its|everything|all|that",
            r"|your|whichever)\b",
        ),
        r"\b(?:is|be|are|gets?) (?:completely |then )?emptied\b|\bmake (?:[a-z]+ ){1,2}empty\b",
        concat!(
            r"\bpour\w*\b[^.;,]{0,40}\b(?:away|out|down the|onto the (?:ground|grass)|on the ground|to",
            r" waste)\b",
        ),
        r"\bthrow\w* (?:[a-z']+ ){0,5}away\b",
    ]);
    let pour = re!([
        concat!(
            r"\b(?:pour\w*|transfer\w*|decant\w*|tip\w*|pump\w*)\b[^.;]{0,60}\b(?:into|in to|to|in) (?:the",
            r" |an)?other",
        ),
        r"\b(?:pour\w*|transfer\w*|decant\w*|tip\w*)\b[^.;]{0,60}\binto\b",
    ]);
    let stops = re!(r"\b(?:until|till|stop\w*|whichever|as soon as|as far as)\b");
    if !fill.is_match(&seen)
        || !tip.is_match(&seen)
        || !pour.is_match(&seen)
        || !stops.is_match(&seen)
        || !starts_empty(&seen)
    {
        return None;
    }
    // "is full" may only be the point where a filling or pouring stops.
    for found in
        re!(r"\b(?:is|are|starts?|begins?|being) (?:already |now |completely |initially )?full\b")
            .find_iter(&seen)
    {
        let from = page.sentence(found.start()).start;
        let before = seen.get(from..found.start()).unwrap_or("");
        if !re!(r"\b(?:until|till|when|once|as soon as|whichever|stop\w*|either)\b")
            .is_match(before)
        {
            return None;
        }
    }
    // Which jug must hold the amount: one named by its size, or any.
    let goal_at = goals.first()?.start;
    let mut target: Option<Option<usize>> = None;
    for goal in goals {
        let sentence = page.sentence(goal.start);
        let lead = page.seen_in(sentence.start..goal.start);
        // What leads up to the amount counts from the last clause on.
        let from = re!(r"[,:]| and | so that | until | that | how ")
            .find_iter(lead)
            .last()
            .map_or(0, |cut| cut.start());
        let asked = format!(
            "{} | {}",
            lead.get(from..).unwrap_or(""),
            page.seen_in(goal.end..sentence.end)
        );
        let held = tellers(&asked, &sizes)?;
        if target.is_some_and(|known| known != held) {
            return None;
        }
        target = Some(held);
    }
    let target = target?;
    for (at, value, after) in page.counts() {
        let jugs = value == sizes.len()
            && !measured(&after)
            && after
                .iter()
                .any(|word| vessel(word) || ["empty", "unmarked", "of"].contains(&word.as_str()));
        let lead = page.low().get(..at).unwrap_or("").trim_end();
        let named = value <= sizes.len()
            && lead
                .rsplit(' ')
                .next()
                .is_some_and(|word| vessel(word.trim_start_matches('\n')));
        let kinds = value == 3
            && after.iter().take(2).any(|word| {
                [
                    "kinds",
                    "types",
                    "sorts",
                    "moves",
                    "actions",
                    "operations",
                    "things",
                    "options",
                    "possible",
                    "allowed",
                    "legal",
                    "steps",
                ]
                .contains(&word.as_str())
            });
        if jugs || kinds || named {
            page.cross_word(at);
        }
    }
    page.drop_labels();
    let rules = Rules {
        asks: re!([concat!(
            r"\b(?:fewest|smallest|least|minimum|minimal|how few|shortest|quickest|lowest|as few|how many ",
            r"(?:moves|steps|actions|operations|turns|goes))\b",
        ),]),
        deny: re!([
            r"\bto go\s*(?:[.;\n]|$)|\b(?:start|begin)(?:ing|s)? with (?:the|a|one)\b",
            r"\b(?:closed|shut|locked)\b",
            concat!(
                r"\b(?:(?:number of|how many|fewest|few|minimum|least) (?:[a-z]+ )?(?:pours|pourings|fills",
                r"|fillings|refills|transfers|litres|liters|gallons|times)|wast(?:ed|ing|es)|how much|water ",
                r"(?:is |gets )?(?:used|drawn|needed)|partial\w*|partly|part of|part-?way|half-?way|some of",
                r"|any amount|as much as|as little|at any (?:point|time|moment|stage)|(?:the|its) (?:larger",
                r"|smaller|bigger|largest|smallest|biggest|big|small|little) (?:one|jug|bucket|[a-z]+)|(?:must",
                r"|should|has to|have to|needs? to) (?:\w+ )?be (?:left )?(?:empty|full|equal)|by eye",
                r"|estimat\w*|guess\w*|marked|graduated|leak\w*|spill\w*|evaporat\w*|full of|filled with",
                r"|already|list|sequence|describe|which (?:moves|steps)|(?:does not|doesn't|don't|do not)",
                r" count|counts? (?:as )?(?:double|two|twice)|free|costs?|most|maximum|longest|impossible",
                r"|third|only once|cannot be (?:filled|emptied|poured)|(?:must|may|can) (?:not|never|only))\b",
            ),
        ]),
        plain: re!([
            concat!(
                r"\btip one [a-z]+ into the ~, stopping once the [a-z]+ you are tipping is empty or the ~ is",
                r" full\b",
            ),
            concat!(
                r"^(?:or |and |then |to |(?:[#~]|possible|allowed|permitted) moves?:? ?|(?:actions|operations",
                r"|moves)[^:]*: )*(?:fill|empty|tip|pour|throw|drain|transfer)\b",
            ),
            r"^[a-z' ]{0,30}\b(?:is|are|both|start|starts|initially|[#~])\b[a-z' ]{0,20}\bempty\b",
            r"^an? [a-z]+ is (?:emptied|filled)\b",
            concat!(
                r"^(?:there is |near(?:by)? is |we have |water source: )?an? (?:[a-z]+ )?(?:tap|pump|well",
                r"|spring|stream|hose)\b(?: (?:is (?:available|there|nearby|at hand)|(?:gives|supplies)",
                r" .*water.*))?$",
            ),
            r"^unlimited\b|^there is (?:unlimited|plenty|an unlimited|no shortage)",
            r"\b(?:no|without) (?:scale|mark|graduation|measuring)",
            concat!(
                r"^(?:each|every)(?: of)?(?: [a-z#~,]+){0,4} (?:counts? as|is|counted as) (?:(?:one|a|a single",
                r"|[#~]) (?:move|step|action|operation|turn)|one|[#~])$",
            ),
            r"^[a-z]+ comes from an? ",
            r"^(?:a|one|each)(?: single)? (?:move|step|action|operation) (?:is|means|consists of)\b",
            r"^[#~] (?:as )?(?:(?:one|a) )?(?:single )?(?:move|step|action|operation)$|^[#~] with\b",
            r"\b(?:poured|pouring) (?:into|from)\b|\bis (?:carried out|filled from)\b",
            r"\b(?:neither|both|none)\b.*\b(?:marks?|markings?|marked|scale|empty)\b",
            r"\bto (?:begin|start) with\b.*\bempty\b",
            r"^(?:an? )?(?:unlimited|endless|plenty of|all the)(?: supply of)? water(?: [a-z ]+)?$",
            r"^(?:a|one) (?:tap|well|spring|pump) with (?:unlimited|plenty of) water$",
            concat!(
                r"^(?:together with|beside|near|by|there is|stands? (?:beside|by)) (?:a|the) (?:tap|well|pump",
                r"|spring|stream|river|fountain|sink)(?: in the yard)?$",
            ),
            r"^(?:emptying|empties|filling|fills) (?:a|one|the|any) [a-z]+(?: (?:completely|fully))?$",
            r"^a drain takes it away$",
            r"^(?:(?:emptying|filling) an? [a-z]+(?: onto the grass)? )?counts as one move$",
            r"^filling an? [a-z]+ to the ~ from the [a-z]+$",
            r"^stopping as soon as the ~ is empty or the ~ is full$",
            r"^stopping when the ~ [a-z ]+ or the ~ [a-z ]+$|^~ at a time$",
            r"^whichever (?:happens|comes|is) (?:~|sooner)$|\bruns dry\b|\bhas nothing left\b",
            r"\bentire contents\b|\bonto the (?:grass|ground)\b",
        ]),
        known: re!([
            concat!(
                r"(?:[#~]|ing|\ba|\bthe|\bone|\bother|\beach|\beither|\bempty|\bboth) (can)(?: (?:and|are|is",
                r"|from|into|to|completely|with|until|in|or|being|onto|out|holds|has)\b|,|$)",
            ),
            r"\b(only) an? [#~]",
            concat!(
                r"\b(can|may|could)(?: (?:be|either|do|also|then))* (?:fill\w*|empt\w*|pour\w*|tip\w*",
                r"|transfer\w*|done|do|[#~])",
            ),
            r"\bthe (only) (?:things?|moves?|actions?|steps?|operations?)\b",
            r"\b(only) (?:these|the following|[#~] )",
            concat!(
                r"\b(until|till|before) (?:it|they|one|either|the|that|whichever|both)[^.;]{0,60}?(?:empty",
                r"|full|runs|run|dry|nothing|no more|filled|used up)",
            ),
            r"\b(can|could) (?:take|give|hold) no more\b|\b(can) (?:end up|be) in (?:either|any)\b",
            r"\b(allowed|permitted) (?:moves?|actions?|steps?|operations?)\b",
            r"\b(?:is|are) (allowed|permitted)\b|\b(allows?|allowed) (?:[#~]|are|to)\b",
            concat!(
                r"\b(needs?|must|has to|have to|needs? to|should|wants to|require[sd]?)\b(?: (?:have|get",
                r"|measure|obtain|contain|hold|be|end up with|to))*(?: out)? (?:exactly|precisely|[#~])",
            ),
            r"\b(after) (?:which|that)\b|\ball (?:i|you|we|she|he) (can|may)\b|\b(only) has\b",
            r"\b(only) have\b",
            r"\b(so that)\b[^.;]{0,40}\b(?:contains?|has|have|holds?|is|are) (?:exactly )?[#~]",
            r"\b(so that) (?:in|there)\b[^.;]{0,30}[#~]|\b(if) [#~] (?:is |are |counts? )?(?:as|counted)\b",
            r"\b(counting) as\b|\b(leave) (?:exactly )?[#~]",
            r"\b(without) (?:any |measuring )?(?:marks?|markings?|gradations?|labels?|scales?)\b",
            concat!(
                r"\b(when) (?:the|either|one|whichever|~)[^.;]{0,50}?(?:empty|full|runs|dry|nothing|no more",
                r"|filled)",
            ),
            r"\b(when) full\b",
        ]),
        free: &["another", "neither", "nor"],
        licence: re!([
            concat!(
                r"\b(?:no|without|nor|not|never|neither)\b[a-z ,]{0,20}\b(?:marks?|marked|markings?",
                r"|gradations?|graduat\w*|scales?|lines|measuring|labels?)\b",
            ),
            r"nothing else|no other (?:text|words|move|action|operation)|no more|nothing left",
            r"if each of these counts as (?:a|one)|(?:only|the) things|other text|no units|no words",
        ]),
        names: &[],
    };
    // The jug that is poured from and the one poured into, and the jugs as
    // they are introduced with their sizes.
    for _ in 0..3 {
        page.own(re!(
            r"\b(?:until|till|or|when|once|stop\w*|whichever|into|to)\b[^.;]{0,80}?\b(first|second|other|latter|former)\b"
        ));
    }
    page.own(re!(r"\b(first|second|other|another)\b[a-z, ]{0,24}#"));
    page.own(re!(
        r"\bto (?:the|its) (top|edge)\b|\b((?:exactly )?one of|any of) (?:the following|these|this)\b|\b(each of these|each of those)(?: [a-z]+)? (?:counts?|is|are)\b|\b(next) to (?:an?|the)\b|\bthere is (also) an? (?:tap|well|pump|fountain|river|stream|sink|drain|hose|trough|spring)\b|\b(one of (?:the|her|his|its|their|your|my)) (?:two |[#~]+ )?(?:empty )?[a-z]+s\b|\b(one of them)\b|\b(?:from|with|using|in|to|into) (another)\b"
    ));
    let asked = page.sentence(goal_at);
    if asked.contains(&goal_at) {
        let text = page.seen_in(asked.clone()).to_string();
        let sized =
            re!(r"\b(?:larger|bigger|largest|biggest|big|large|smaller|smallest|small|little)\b");
        let spans: Vec<Range<usize>> = sized
            .find_iter(&text)
            // "With as little water as possible" is another goal.
            .filter(|m| !text.get(..m.start()).unwrap_or("").ends_with("as "))
            .map(|m| asked.start + m.start()..asked.start + m.end())
            .collect();
        for span in spans {
            page.cross(span);
        }
    }
    page.own(re!(
        r"\b(?:smallest|lowest|least) (?:possible )?(?:number|count)\b"
    ));
    page.eat(re!(
        r"\b(?:nothing|neither|none)(?: of (?:them|the [a-z]+|which))?(?: is| are)? marked\b"
    ));
    page.eat(re!(
        r"\b(?:not|neither|un)(?: is| of [a-z]+(?: is)?)? ?(?:marked|graduated)\b|\bunmarked\b"
    ));
    if !matches!(form, Form::Digits) || !rules.asks.is_match(&seen) || !sound(&page, &rules) {
        return None;
    }
    Some(jug_moves(&sizes, wanted, target)?.to_string())
}

/// Which jug the words around the wanted amount point at: `Some(None)`
/// for any of them, `None` when it is not clear.
fn tellers(asked: &str, sizes: &[usize]) -> Option<Option<usize>> {
    let measures: Vec<usize> = re!(
        r"\b(\d{1,3})[- ]?(?:litre|liter|l\b|decilit|dl|gal|pint|quart|cup|ml|millilit|cl|centilit|oz|ounce|unit)"
    )
    .captures_iter(asked)
    .filter_map(|found| found.get(1)?.as_str().parse().ok())
    .collect();
    let named: Vec<usize> = sizes
        .iter()
        .enumerate()
        .filter(|(_, size)| measures.contains(size))
        .map(|(at, _)| at)
        .collect();
    let asked = re!(r"\b(?:smallest|least|lowest) (?:possible )?(?:number|count)\b")
        .replace_all(asked, "#");
    let asked = asked.as_ref();
    let larger = re!(r"\b(?:larger|bigger|largest|biggest|big|large)\b").is_match(asked);
    let smaller = re!(r"\b(?:smaller|smallest|small|little|littlest)\b").is_match(asked);
    let most = sizes
        .iter()
        .enumerate()
        .max_by_key(|(_, size)| **size)
        .map(|(at, _)| at);
    let least = sizes
        .iter()
        .enumerate()
        .min_by_key(|(_, size)| **size)
        .map(|(at, _)| at);
    // A jug pointed at without its size, or an amount spread over the
    // jugs, is not read.
    let any = re!(r"\b(?:one of|either|any|some|one [a-z]+)\b").is_match(asked);
    let spread = re!([concat!(
        r"\b(?:both|each|all|total|combined|together|altogether|sum|between them|other|others|rest",
        r"|remaining|while|whilst|empty)\b",
    ),]);
    let pointed = re!(
        r"\b(?:first|second|third|another|it (?:holds|contains|has)|in it|latter|former|that (?:one|jug))\b"
    );
    if spread.is_match(asked) || (!any && pointed.is_match(asked)) {
        return None;
    }
    match (named.as_slice(), larger, smaller) {
        ([], false, false) => Some(None),
        ([at], false, false) => Some(Some(*at)),
        ([], true, false) => Some(most),
        ([], false, true) => Some(least),
        (all, false, false) if all.len() == sizes.len() => Some(None),
        _ => None,
    }
}
