//! Networks of named places read from any layout: the shortest way
//! between two places, with or without one link, and the cheapest set of
//! links that joins every place.
use super::asked::{measured_so, unsure, wants, Asks, LEAD, LEAST, UNITS};
use super::page::{
    is_plain_letter, measured, one_unit, order_keys, sound, words, Form, Page, Rules,
};
use crate::harness::pattern::Regex;
use std::ops::Range;

const MAX_PLACES: usize = 40;
const MAX_LINKS: usize = 200;

struct Net {
    places: Vec<String>,
    links: Vec<(usize, usize, u64)>,
}

impl Net {
    fn place(&self, name: &str) -> Option<usize> {
        self.places.iter().position(|known| known == name)
    }

    fn link(&self, a: usize, b: usize) -> Option<usize> {
        self.links
            .iter()
            .position(|&(x, y, _)| (x, y) == (a, b) || (x, y) == (b, a))
    }
}

/// The unit named between two list entries that nothing else stands
/// between, or `None` when there is more.
fn joint(gap: &str) -> Option<Option<&str>> {
    let found = re!(
        r"^(?:[ -]?([a-z]+)\b)?\)?[\s,;.|*-]*(?:\b(?:and|then|also)\b)?[\s,;.|*-]*(?:\bthe )?$"
    )
    .captures(gap)?;
    let unit = found.get(1).map(|unit| unit.as_str());
    Some(unit.filter(|unit| !["and", "then", "also"].contains(unit)))
}

// The one list of links: capitalised pairs each followed by a number, as
// "Avon-Brook 7", "Avon to Brook: 7 km", "between Avon and Brook (7 km)"
// or a table row "Avon | Brook | 7".
fn links(page: &mut Page) -> Option<Net> {
    let entry = re!(
        r"\b(?:[Bb]etween |[Ff]rom )?([A-Z][A-Za-z']*)(?: ?- ?| to | and | ?\| ?| ?/ ?| ?<-> ?)([A-Z][A-Za-z']*)(?:(?: ?[:=|/]| is| at| of| -| costs?| for| takes?| in)? ?\(?|, ?)(\d{1,6})\b"
    );
    let mut net = Net {
        places: Vec::new(),
        links: Vec::new(),
    };
    let mut spans: Vec<Range<usize>> = Vec::new();
    let raw = page.raw().to_string();
    for found in entry.captures_iter(&raw) {
        let (all, a, b, length) = (found.get(0)?, found.get(1)?, found.get(2)?, found.get(3)?);
        let length: u64 = length.as_str().parse().ok()?;
        let mut index = |name: &str| match net.place(name) {
            Some(at) => Some(at),
            None if net.places.len() < MAX_PLACES => {
                net.places.push(name.to_string());
                Some(net.places.len() - 1)
            }
            None => None,
        };
        let (a, b) = (index(a.as_str())?, index(b.as_str())?);
        if length == 0 || a == b || net.link(a, b).is_some() || net.links.len() >= MAX_LINKS {
            return None;
        }
        net.links.push((a, b, length));
        spans.push(all.range());
    }
    if net.links.len() < 3 {
        return None;
    }
    // Every entry stands in the same run, in the same unit.
    let mut unit: Option<Option<&str>> = None;
    for pair in spans.windows(2) {
        let [before, after] = pair else {
            return None;
        };
        let here = joint(raw.get(before.end..after.start)?)?;
        if *unit.get_or_insert(here) != here {
            return None;
        }
    }
    let mut end = spans.last()?.end;
    if let Some(unit) = unit.flatten() {
        let rest = raw.get(end..)?;
        end = raw.len()
            - rest
                .trim_start_matches([' ', '-'])
                .strip_prefix(unit)?
                .len();
    }
    page.cross(spans.first()?.start..end);
    Some(net)
}

/// A name of a place that is still standing, as a span.
fn mentions(page: &Page, net: &Net) -> Vec<Range<usize>> {
    re!(r"\b[A-Z][A-Za-z']*")
        .find_iter(page.raw())
        .map(|m| m.range())
        .filter(|span| {
            page.standing(span.clone()) && net.place(page.original(span.clone())).is_some()
        })
        .filter(|span| span.len() > 1 || !is_plain_letter(page, span.start, &net.places))
        .collect()
}

// A spelled-out list of the places, and every stated count of them, must
// agree with the places the links name.
fn tally(page: &mut Page, net: &Net) -> Option<()> {
    let roster = re!(r"\b[A-Z][A-Za-z']*(?:(?:, and |, | and )[A-Z][A-Za-z']*){2,}");
    let rosters: Vec<Range<usize>> = roster
        .find_iter(page.raw())
        .map(|m| m.range())
        .filter(|span| page.standing(span.clone()))
        .collect();
    for span in rosters {
        let names: Vec<&str> = page
            .original(span.clone())
            .split(|c: char| !c.is_ascii_alphabetic() && c != '\'')
            .filter(|word| !word.is_empty() && *word != "and")
            .collect();
        if names
            .iter()
            .filter(|name| net.place(name).is_some())
            .count()
            < 2
        {
            continue;
        }
        let mut seen = vec![false; net.places.len()];
        for name in names {
            let slot = seen.get_mut(net.place(name)?)?;
            if std::mem::replace(slot, true) {
                return None;
            }
        }
        if seen.contains(&false) {
            return None;
        }
        page.cross(span);
    }
    for (at, value, after) in page.counts() {
        let lead = page.low().get(..at).unwrap_or("").trim_end();
        // "between any two huts", "two places are connected if".
        let any_two = value == 2
            && (lead.ends_with(" any")
                || lead.ends_with(" same")
                || after
                    .get(1)
                    .is_some_and(|next| next == "are" || next == "count")
                    && after.get(2).is_some_and(|next| {
                        ["connected", "joined", "linked", "as"].contains(&next.as_str())
                    }));
        let ways = value == 2
            && after
                .first()
                .is_some_and(|next| ["way", "ways", "directions"].contains(&next.as_str()));
        // "I need two numbers": the two answers a reply object holds.
        let answers = value == 2
            && after.first().is_some_and(|next| {
                [
                    "numbers",
                    "figures",
                    "things",
                    "questions",
                    "answers",
                    "values",
                    "distances",
                    "lengths",
                    "quantities",
                    "results",
                ]
                .contains(&next.as_str())
            });
        if (value == net.places.len() && !measured(&after)) || ways || answers || any_two {
            page.cross_word(at);
        }
    }
    Some(())
}

/// Pairs of places named outside the list.
struct Pairs {
    /// Named as one link, with the span of what is said about each.
    links: Vec<(usize, Range<usize>)>,
    /// Named as the two ends of a journey.
    ends: Vec<(usize, usize)>,
}

// "the Dell-Eyam road", "the track between Dale and Edge", "from Avon to
// Holt": a hyphenated pair is a link; a pair in words is a link when the
// words around it speak of the link, and the ends of the journey otherwise.
// Without a journey (`about_link` is none) every pair is a link.
fn pairs(page: &mut Page, net: &Net, about_link: Option<&Regex>) -> Option<Pairs> {
    let pair = re!(
        r"\b(?:([Ff]rom|[Bb]etween|[Jj]oin(?:ing|s)|[Ll]ink(?:ing|s)|[Cc]onnect(?:ing|s)) )?([A-Z][A-Za-z']*)( ?- ?| to | and | with )([A-Z][A-Za-z']*)\b"
    );
    let mut out = Pairs {
        links: Vec::new(),
        ends: Vec::new(),
    };
    let raw = page.raw().to_string();
    for found in pair.captures_iter(&raw) {
        let (all, a, joint, b) = (found.get(0)?, found.get(2)?, found.get(3)?, found.get(4)?);
        if !page.standing(a.start()..b.end()) {
            continue;
        }
        let (Some(a), Some(b)) = (net.place(a.as_str()), net.place(b.as_str())) else {
            continue;
        };
        let lead = found.get(1).map(|m| m.as_str().to_ascii_lowercase());
        let sentence = page.sentence(all.start());
        // The few words on either side of the pair.
        let near = {
            let seen = page.seen();
            let before = seen.get(sentence.start..all.start()).unwrap_or("");
            let after = seen.get(all.end()..sentence.end).unwrap_or("");
            let tail: Vec<&str> = before.split_whitespace().rev().take(4).collect();
            let head: Vec<&str> = after.split_whitespace().take(6).collect();
            format!("{} | {}", tail.join(" "), head.join(" "))
        };
        let hyphen = joint.as_str().trim() == "-";
        let joining = matches!(
            lead.as_deref(),
            Some("joining" | "joins" | "linking" | "links" | "connecting" | "connects")
        );
        let from = lead.as_deref() == Some("from");
        if joint.as_str() == " with " && !joining {
            continue;
        }
        // "the road from Avon to Brook is closed" names a link too.
        let after = page.seen().get(all.end()..sentence.end).unwrap_or("");
        let stated = re!(
            r"^ (?:[a-z]+ )?(?:is|are|was|were|has|had|will|being|gets?|got|stays?|remains?|cannot|can't|may)\b"
        )
        .is_match(after);
        let as_link = hyphen
            || joining
            || about_link.is_none_or(|about| about.is_match(&near) && (!from || stated));
        if as_link {
            // What is said of the link follows it, or else leads up to it.
            let after = all.end()..sentence.end;
            let said = match about_link {
                None => sentence,
                Some(about) if about.is_match(page.seen_in(after.clone())) => after,
                Some(_) => sentence.start..all.start(),
            };
            out.links.push((net.link(a, b)?, said));
        } else if a != b {
            out.ends.push((a, b));
        } else {
            return None;
        }
        page.cross(all.range());
    }
    Some(out)
}

/// Ways of speaking of the rest of a network that set no rule.
fn plain_talk(page: &mut Page) {
    page.own(re!(
        r"\b(?:no|any|each|every|all(?: of)?(?: the)?|through|via|over|by way of|by|at|in|or|than|from|to|of) (?:the )?(others?|another)\b|\b(?:reach|walk|visit|get to|use|along|to|from|travel) (each of them|any of them|every one of them)\b|\b(one another)\b|\b(two) [a-z]+ can [a-z]+ if\b"
    ));
    page.own(re!(
        r"\bother (?:than (?:these|those|them|the ones)|[a-z]+ (?:do not|don't) exist)\b|\b(first),? (?:with (?:all|every)|when (?:all|every))\b|\b(?:find|compute|calculate|give|state|do|work) (?:it|this|that|the same)(?: out)? (again)\b"
    ));
    page.own(re!(r"\b(?:on )?(a day) when\b|\b(any of) the [a-z]+ (?:may|can|could) be (?:used|taken)\b|\b(also) (?:says?|told|tells|mentions?|mentioned)\b"));
    page.own(re!(r"\bwithout (?:that|this|the) [a-z]+ (too)\b"));
    page.own(re!(r"\b(?:(every one of|any one of|edges?|there and back)|(?:gravel|build|lay|choose|pick|open) (some of))\b"));
}

/// Shortest distance by repeated relaxation; `skip` is a closed link.
fn distance(net: &Net, from: usize, to: usize, skip: Option<usize>) -> Option<u64> {
    let mut best: Vec<Option<u64>> = vec![None; net.places.len()];
    *best.get_mut(from)? = Some(0);
    for _ in 0..net.places.len() {
        let mut changed = false;
        for (at, &(a, b, length)) in net.links.iter().enumerate() {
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

/// Words that say a link cannot be travelled.
fn closed() -> &'static Regex {
    re!([concat!(
        r"\b(?:clos(?:ed?|ure|es|ing)\b|shut|block(?:ed|age|s)|flood(?:ed|ing|s)?|wash(?:ed|es)",
        r"|collaps(?:ed|es)|(?:re-?)?surfac(?:ed|ing)|re-?(?:roof|build|built|laid|lay|pav)|repair",
        r"|drain(?:ed)?|impassable|out of (?:use|action|service|order|commission|bounds)|off[- ]limits",
        r"|under(?: ?water| construction| repair)|submerged|(?:not|n't|never|cannot|no longer) (?:be",
        r" )?(?:work|run|use|usable|available|open|operat|pass|cross|travel|navig)|(?:no|nobody",
        r"|no[- ]one|nothing)(?: [a-z]+)? (?:can|may|could) (?:[a-z]+ )?(?:pass|cross|use|travel|get",
        r"|go|walk)|unusable|unavailable|removed?|landslide|rockfall|avalanche|broken|burst|damaged",
        r"|fail(?:ed|s)?|cut off|fenced|taped|sealed|barred|snowed|iced|frozen|destroyed|gone",
        r"|suspended|cancel+ed|disabled|offline|without|avoid\w*|missing|deleted|dug up|torn up|fallen",
        r" in|down\b)",
    ),])
}

/// The two ends of a journey named one by one: "an explorer at Glenn wants
/// to get to Yarm". The way back is as long, so which is which is no matter.
fn apart(page: &mut Page, net: &Net) -> Option<(usize, usize)> {
    let left = mentions(page, net);
    let mut ends: Vec<usize> = Vec::new();
    let (mut leaves, mut arrives) = (false, false);
    for span in &left {
        let place = net.place(page.original(span.clone()))?;
        if !ends.contains(&place) {
            ends.push(place);
        }
        let lead = page.seen_in(page.sentence(span.start).start..span.start);
        leaves |= re!(r"\b(?:at|in|from|leav\w+|depart\w*|start\w*) $").is_match(lead);
        arrives |= re!(r"\b(?:to|for|reach\w*|towards|into) $").is_match(lead);
    }
    let [from, to] = ends.as_slice() else {
        return None;
    };
    for span in left {
        page.cross(span);
    }
    (leaves && arrives).then_some((*from, *to))
}

/// What one goes along from place to place. A "road" is one link here, so
/// "the shortest road" is not said of a journey.
const WAY: &str =
    r"(?:routes?|ways?|paths?|walks?|drives?|rides?|trips?|journeys?|hikes?|sails?|connections?)";

const FAR: &str = r"(?:distance|length|total length|total distance|delay|total delay|time|total time|travel time|journey time|travelling time)";

/// The ways of asking how far it is.
fn journey<'a>() -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "{lead}(?: {least})?(?: possible| total)? {far}(?: in {units})?(?: (?:of|for|along|by) (?:the |an? )?",
                "(?:very )?{least}(?: possible)?(?: [a-z]+ing)? {way})?\\b",
                "|{lead} {least}(?: possible| total| overall)*(?: in {units})?(?: [a-z]+ing)?(?: {units}(?: long)?)? (?:{way}|{far})\\b",
                "|{lead} {least}(?: possible)? number of (?P<noun>[a-z]+)\\b",
                "|{lead} (?:it|that|this|the same)(?: {far})?(?: again)?\\b",
                "|^how (?:far|long|short|quickly|soon) (?:is|are|will|would|does|do|can|could|must|at)\\b",
                "|^how (?:many|few) {units}(?: long)? (?:is|are|will|would|does|do|can|could|must|at|from|separate|lie)\\b",
                "|^what does (?:it|that|this)(?: {far})? become\\b",
            ),
            lead = LEAD,
            least = LEAST,
            far = FAR,
            units = UNITS,
            way = WAY,
        )),
        tail: re!(&format!(
            concat!(
                r"^(?:between|when|while|if|once|after|because|every|all|any|open|usable|used|use|using|available|clear",
                r"|now|then|normally|usually|today|day|again|assuming|suppose|supposing|given|where|not|no|longer",
                r"|cannot|can't|without|out|under|down|washed|along|by|least|minimum|most|walk|walks|drive",
                r"|drives|go|goes|going|travel|travels|ride|rides|cycle|sail|crawl|cover|take|takes|reach|start",
                r"|starting|ending|total|distance|length|long|{least}|{way}|{units}",
                r"|clos\w*|shut|block\w*|flood\w*|repair\w*|remov\w*|broken|impassable|unavailable|destroyed)$",
            ),
            least = LEAST,
            way = WAY,
            units = UNITS,
        )),
        best: re!(&format!(r"^(?:{WAY}|{FAR}|{UNITS}|number|total)$")),
        counts: &|noun| re!(&format!("^{UNITS}$")).is_match(noun),
        done: false,
        says: re!(&format!(
            r"^(?:lengths?|distances?|times?|delays?|total|{UNITS})$"
        )),
    }
}

/// Whether "the shortest path" may be meant of the one link between the two
/// places: the links are called so, and one of them joins the ends.
fn doubtful(page: &Page, direct: bool) -> bool {
    let named = re!(&format!(
        r"\b{LEAST}(?: possible)?(?: [a-z]+ing)? ({WAY})\b"
    ));
    direct
        && named.captures_iter(page.seen()).any(|found| {
            found.get(1).is_some_and(|noun| {
                let linked = re!(&format!(
                    r"\b(?:these|those|following|two-way|by|only|undirected) (?:[a-z-]+ )?({WAY})\b"
                ));
                linked.captures_iter(page.seen()).any(|found| {
                    found
                        .get(1)
                        .is_some_and(|other| super::same_noun(other.as_str(), noun.as_str()))
                })
            })
        })
}

/// Whether the text asks that the places as such be called at: "every
/// village must be visited".
fn tours(page: &Page, count: usize) -> bool {
    let mut nouns: Vec<String> = [
        "other", "town", "village", "place", "point", "stop", "city", "station", "site", "node",
        "stage",
    ]
    .map(String::from)
    .to_vec();
    let all = words(page.seen(), 0);
    for (index, (_, word)) in all.iter().enumerate() {
        if super::count(word) == Some(count) {
            nouns.extend(
                all.iter()
                    .skip(index + 1)
                    .take(3)
                    .filter_map(|(_, word)| word.strip_suffix('s'))
                    .map(String::from),
            );
        }
    }
    let every = re!(
        r"\b(?:every|each|all|both)(?: one)?(?: of)?(?: the| its| their| these)?(?: other| [a-z]+)? ([a-z]+)\b"
    );
    let call = re!([concat!(
        r"\b(?:must|has to|have to|needs? to|wants?|visit\w*|pass\w*|see|sees|call\w*|stop\w*|once",
        r"|deliver\w*|collect\w*|through)\b",
    ),]);
    page.sentences().into_iter().any(|(span, _)| {
        let text = page.seen_in(span);
        call.is_match(text)
            && every.captures_iter(text).any(|found| {
                found.get(1).is_some_and(|noun| {
                    nouns
                        .iter()
                        .any(|known| noun.as_str().starts_with(known.as_str()))
                })
            })
    })
}

pub(super) fn shortest(mut page: Page, form: Form) -> Option<String> {
    let net = links(&mut page)?;
    let goal = re!([concat!(
        r"\b(?:shortest|quickest|fastest|least|minimum|minimal|smallest|lowest|how far|how long|how",
        r" quickly|how soon|(?:fewest|as few) (?:km|kilomet|miles|metres|meters|minutes|hours|seconds)",
        r"|how many (?:km|kilomet|miles|leagues|furlongs|metres|meters|minutes|hours|seconds))",
    ),]);
    if !goal.is_match(page.seen()) {
        return None;
    }
    tally(&mut page, &net)?;
    let mut found = pairs(&mut page, &net, Some(closed()))?;
    if found.ends.is_empty() {
        found.ends.extend(apart(&mut page, &net));
    }
    page.drop_labels();
    plain_talk(&mut page);
    // One link at most is out of use, and its sentence says so plainly.
    let mut shut: Option<(usize, Range<usize>)> = None;
    for (link, sentence) in found.links {
        let text = page.seen_in(sentence.clone());
        let undone = re!([
            r"\b(?:not|no longer|never|n't) (?:[a-z]+ )?(?:closed|shut|blocked|flooded|removed|avoid)",
            r"\bre-?open|\bopen again\b|\b(?:is|are|stays?|remains?) (?:still |now |always )?open\b",
            r"\brepaired\b|\bmust be (?:used|taken|walked)\b",
        ]);
        if !closed().is_match(text) || undone.is_match(text) {
            return None;
        }
        if shut.as_ref().is_some_and(|(known, _)| *known != link) {
            return None;
        }
        shut.get_or_insert((link, sentence));
    }
    let &(from, to) = found.ends.first()?;
    // "From Avon to Dell and from Dell to Avon" is there and back.
    let same = |&ends: &(usize, usize)| ends == (from, to);
    // A link out of use that is not named by its ends is not read.
    let vague = re!(
        r"\b(?:closed|shut|blocked|flooded|impassable|collapsed|out of (?:use|action|service)|under repair)\b"
    );
    let clear = re!(
        r"\b(?:no|nothing|none|never|not|isn't|aren't)\b[^.;,]{0,40}\b(?:closed|shut|blocked|flooded|impassable)\b"
    );
    let extreme =
        re!(r"\b(?:shortest|longest)(?: [a-z]+)? (?:is|has|was|are)\b").is_match(page.low());
    if extreme && closed().is_match(page.seen()) {
        return None;
    }
    if unsure(&page, closed()) {
        return None;
    }
    if shut.is_none() && vague.is_match(&clear.replace_all(page.seen(), " ")) {
        return None;
    }
    if !found.ends.iter().all(same)
        || !mentions(&page, &net).is_empty()
        || tours(&page, net.places.len())
        || !wants(&page, &journey())
        || !measured_so(&page)
        || doubtful(&page, net.link(from, to).is_some())
        || !one_unit(&mut page)
    {
        return None;
    }
    let rules = Rules {
        asks: re!([concat!(
            r"\b(?:short|quick|fast|least|minim|smallest|lowest|how (?:far|long|many|soon|quickly)|",
            r"(?:fewest|as few) |again\b)",
        ),]),
        deny: re!([
            r"\bdone with\b|\bcounts? (?:as|for|double)\b",
            concat!(
                r"\b(?:longest|maximum|furthest|farthest|greatest|one-way|oneway|one way|directed|(?:one|a",
                r" single|that|this|given) direction|direction (?:shown|listed|given|stated|only)|backwards?",
                r"|reverse|returns?|returning|round trip|and back|first[- ]named|named first|(?:must|has to",
                r"|have to|needs? to) (?:pass|go|travel|call|stop|visit|use|cross)|must be (?:visited|used",
                r"|taken)|slow(?:s|er|ed)?|detours?|stop(?:s|ping)? at|be back|back (?:where|at|in|to|home)",
                r"|lengthened|shortened|widened|calls? at|via|diagonal\w*|tolls?|fees?|fares?|speed|traffic ",
                r"(?:jam|light)|heavy traffic|uphill|downhill|steep|how many (?:roads|links|stops|towns|edges",
                r"|hops|tracks|lanes|legs)|(?:number of|fewest|as few) (?:roads|links|stops|towns|edges|hops",
                r"|tracks|lanes|legs|changes)|which (?:roads|route|path|towns|way|tracks|lanes) (?:is|are",
                r"|should|does|do|to|must|would|will)|list the|name the|each way|there and)\b",
            ),
        ]),
        plain: re!([
            r"\b(?:both|either) (?:ways?|directions?)\b|^(?:pairs|places|towns|[a-z]+) not listed\b",
            r"^between (?:some|certain) [a-z]+ there (?:is|are)\b",
            concat!(
                r"^the (?:table|list|map|figures?|numbers?) (?:gives?|shows?|lists?) (?:every|each|all",
                r"|the)\b[^,]*$",
            ),
            r"^(?:undirected|weighted)\b",
            r"\bno (?:direct )?(?:road|link|path|track|connection|route)s?\b[^,]*\b(?:between|other|exist)",
            r"\bno [#~]? ?(?:direct )?[a-z]+s?(?: exist| than| besides|$)",
            r"^[#~] [a-z]+ (?:do not|don't) exist$|[#~]-way\b|[#~] directions\b|\bthere are no [a-z ]*~$",
            r"\bwhichever (?:way|direction)\b|\bin (?:either|both) directions?\b",
            r"^(?:is |are )?(?:out of use|closed|shut|blocked|impassable)$",
            r"^(?:and |so )?(?:it )?(?:cannot|can't) be used$|^(?:it )?has to be avoided$",
            r"^these are all the [a-z]+ there are$|^all [a-z]+ (?:are )?(?:bidirectional|two-way)$",
            r"^no [a-z]+ can get through(?: it)?(?: [a-z ]+)?$|^some [a-z]+ between them$",
            r"^can no longer be used$|^(?:and )?shortest distance in [a-z]+$",
            r"^a handful of (?:[a-z]+ )?[a-z]+ between them$",
            r"^the following (?:undirected |two-way )?[a-z]+$",
            r"^where the number is the [a-z ]*length in [a-z]+$",
            r"^our ~ [a-z]+ are connected by the [a-z]+ below$|^represents a network of ~ [a-z]+$",
            r"^the [a-z]+ take$",
        ]),
        known: re!([
            concat!(
                r"#[^.;]{0,60}\b(<not>) (?:be )?(?:work|working|usable|used|open|passable|available|in use|run",
                r"|running)\b",
            ),
            r"\b(<not>) (?:be )?(?:use|cross|take|used|go through|go along) (?:that|this|it|the closed)\b",
            r"\b(?:road|link|path|pair)s? (not) listed\b|\b(can|may) [a-z ]{0,40}[#~] directions\b",
            r"\b(can|could|may|might)\b[a-z ]{0,50} (?:both|either|two|#+) (?:ways?|directions?)",
            r"\b(only) (?:by|through|along|with|via|the following|these|those)\b|\bthe (only) [a-z]+",
            r"\bthese are (only)",
            concat!(
                r"#[^.;]{0,60}\b(cannot|can't|can not|may not|must not|mustn't|must never|may never|can never",
                r"|should not|shouldn't|can no longer|may no longer|must|may|might)\b",
            ),
            concat!(
                r"\b(cannot|can't|can not|may not|must not|mustn't|must never|may never|can never|should not",
                r"|shouldn't|can no longer|may no longer|must|may|might)\b[^.;]{0,30}#",
            ),
            r"\b(?:nobody|no one|no-one|nothing) (can|could|may|might)\b|\b(cannot|can't) use that\b",
            r"\b(?:that|it) (cannot|can't|may not|can no longer) be (?:used|crossed|travelled|taken)\b",
            r"\b(after) (?:the|a|each) (?:#|pair|flood|storm|landslide|rockfall)",
            r"\b(until) (?:further notice|spring|next)\b|\b(required) to (?:travel|go|get|find)\b",
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|wants to) (?:get|go|travel|drive|walk|ride",
                r"|cycle|take|reach|deliver|be delivered|bring|carry|send|find)\b[^.;,]{0,40}#",
            ),
            r"\b(may|can)\b[^.;]{0,40} (?:whichever|any) (?:ways?|directions?)\b",
            concat!(
                r"#[^.;]{0,60}\b(?:no|nothing|nobody) (?:[a-z]+ )?(can|may|could) (?:get|pass|go|travel|cross",
                r"|use|be|sail|walk|drive)\b",
            ),
            r"\b(needed) (?:are|is|for)\b",
            concat!(
                r"\b(when|if|while|once|with) (?:all|every|each|any|nothing|no|none)\b[^.;,#]{0,40}\b(?:open",
                r"|usable|used|available|passable|running|free|clear|in use|closed|shut|working)\b",
            ),
            r"\b(if|when|while|once|assuming|given that|after|whenever) [^.;,#]{0,40}#",
            concat!(
                r"\b(if|when|while|once) (?:it|(?:that|this|the) [a-z]+) (?:is|are) (?:not )?(?:open|usable",
                r"|used|available|passable|running|free|clear|in use|closed|shut|working)\b",
            ),
            r"\b(?:not )?(ignoring|counting) (?:any |the |all )?(?:waiting|time|stops|delays|breaks)\b",
            r"#[^.;,]{0,40}\b(?:when|if|while) (?:closed|flooded)\b",
            r"\b(without) (?:that|this|the|using)(?: [a-z]+)?(?: #|$|,|\.)",
            concat!(
                r"\b(without) (?:that|this) (?:road|lane|track|path|link|street|trail|route|bridge|line",
                r"|stretch)\b",
            ),
            r"\b(when) ~|\b(?:walk|drive|ride|travel|go|cycle|sail) (as little as) possible\b",
        ]),
        free: &[],
        licence: re!([
            r"clos|shut|block|flood|wash|collaps|resurfac|repair|drain|impass|out of|work|use|usable|avail",
            r"landslide|no longer|broken|damag|snow|other|else|exist",
            r"same (?:two|places|journey|trip|day|whichever|either|both|in)|count|wait|time spent|stops?",
            r"pass|get through|besides|listed|direct|necessary|need be",
            concat!(
                r"that (?:lane|road|link|track|path|route|line|stretch|section|bridge|edge|connection|leg",
                r"|segment|trail|street)",
            ),
        ]),
        names: &net.places,
    };
    if !sound(&page, &rules) {
        return None;
    }
    let all_open = distance(&net, from, to, None)?;
    // How many sentences ask, and whether one speaks of every link in use.
    let asked = page
        .sentences()
        .into_iter()
        .filter(|(span, _)| goal.is_match(page.seen_in(span.clone())))
        .count();
    let both = re!([
        r"\b(?:when|while|with|if) (?:all|every|any|each)\b|\bnormal|\busual|\bfirst with\b",
        r"\bfull network\b|\band (?:what|how)\b",
    ])
    .is_match(page.seen());
    match (form, shut) {
        (Form::Keys(keys), Some((link, sentence))) => {
            let order = order_keys(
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
                        "passable",
                        "any",
                        "every",
                        "ordinary",
                        "standard",
                        "intact",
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
                        "reduced",
                        "washed",
                        "repairs",
                        "resurfacing",
                        "roadworks",
                        "broken",
                        "collapsed",
                        "drained",
                    ],
                ],
                ["", page.seen_in(sentence.clone())],
                goal.find(page.seen())?.start() < sentence.start,
            )?;
            let values = [all_open, distance(&net, from, to, Some(link))?];
            let mut map = crate::harness::ordered::Object::new();
            for (key, part) in keys.iter().zip(order) {
                map.insert(key.clone(), serde_json::Value::from(*values.get(part)?));
            }
            (keys.len() == 2).then(|| Some(map.to_string()))?
        }
        // One number is wanted: with a link out of use, the question must
        // not also ask about the day when every link is open.
        (Form::Digits, Some((link, _))) if asked == 1 && !both => {
            Some(distance(&net, from, to, Some(link))?.to_string())
        }
        (Form::Digits, None) => Some(all_open.to_string()),
        _ => None,
    }
}

fn root(parent: &[usize], mut at: usize) -> Option<usize> {
    for _ in 0..=parent.len() {
        let up = *parent.get(at)?;
        if up == at {
            return Some(at);
        }
        at = up;
    }
    None
}

const MONEY: &str = r"(?:costs?|price|budget|sum|outlay|expense|expenditure|bill|spending|spend)";

/// The ways of asking for the cost of the whole network.
fn outlay<'a>() -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "{lead} (?:{least}(?: possible)? )?(?:(?:possible|total|overall|combined|yearly|annual|full",
                "|whole|[a-z]+ing) )*{money}\\b",
                "|{lead} its (?:total )?{money}\\b",
                "|{lead} {least}(?: possible)? (?:amount|total)\\b",
                "|{lead} total {money} of (?:the |an? )?{least}\\b",
                "|{lead} {least}(?: possible)?(?: connected| spanning)? (?:network|system|spanning tree|set of [a-z]+s)\\b.* cost\\b",
                "|^how (?:much|many (?P<noun>[a-z]+)|little|cheaply) (?:must|does|do|will|would|can|could|should|is|has)\\b",
            ),
            lead = LEAD,
            least = LEAST,
            money = MONEY,
        )),
        tail: re!(&format!(
            concat!(
                r"^(?:connect\w*|join\w*|link\w*|tie|ties|tying|lay|laying|build|building|built|included|including",
                r"|every|everything|all|together|least|minimum|total|{money}|{least}|spend|spent|pay|paid",
                r"|network|system|tree|spanning|set|by|if|tens|hundreds|thousands|thousand|millions|million",
                r"|hundred|~|bridge|link|cable|yearly|must|other|into|one|single|any)$",
            ),
            least = LEAST,
            money = MONEY,
        )),
        best: re!(&format!(
            r"^(?:{MONEY}|network|system|tree|spanning|set|amount|total|number|way)$"
        )),
        counts: &|noun| re!(r"^(?:tens|hundreds|thousands|millions|pounds|dollars|euros|crowns)$").is_match(noun),
        done: false,
        says: re!(r"^(?:costs?|prices?|total|amount|sum|tens|hundreds|thousands|millions)$"),
    }
}

pub(super) fn spanning(mut page: Page, form: Form) -> Option<String> {
    let net = links(&mut page)?;
    let seen = page.seen().to_string();
    let cost = re!(
        r"\b(?:cost|price|spen[dt]|cheap|expens|budget|outlay|bill|pay|fee|sum\b|total|spanning tree)"
    );
    let least = re!(
        r"\b(?:least|minimum|minimal|lowest|smallest|cheapest|how little|as little|how cheaply|as cheaply|at best)\b"
    );
    let joined = re!([
        concat!(
            r"\b(?:connect|link|join|network|reach|tie|tied|hook|wire|interconnect|communicat|exchange",
            r"|system|circuit|supplied|spanning tree)",
        ),
        r"\b(?:any|each|every)\b[^.;]{0,60}\b(?:any|every|each|all)(?: of)?(?: the)? others?\b",
        r"\bbetween any two\b",
    ]);
    if !cost.is_match(&seen) || !least.is_match(&seen) || !joined.is_match(&seen) {
        return None;
    }
    tally(&mut page, &net)?;
    let forced = re!([concat!(
        r"\b(?:must|has to|have to|had to|already|promis|sign|contract|agree|mandator|compulsor",
        r"|obligator|insist|demand|requir|definitely|regardless|in any case|in every case|whatever|no",
        r" matter|includ|part of|go(?:es|ing)? ahead|under construction|ordered|given that|will be|is",
        r" laid|committed|guarantee|deposit|decided|fixed|certain|paid|oblig|demand|begun|beg[au]n",
        r"|started|condition|anyway|in any event|has been laid|goes in|going in)",
    ),]);
    let found = pairs(&mut page, &net, None)?;
    page.drop_labels();
    plain_talk(&mut page);
    let mut musts: Vec<usize> = Vec::new();
    let mut promises = Vec::new();
    for (link, sentence) in found.links {
        // "We must join them all: ..." says nothing of what follows the colon.
        let text = page
            .seen_in(sentence.clone())
            .rsplit(':')
            .next()
            .unwrap_or("");
        let barred = re!([concat!(
            r"\b(?:not|never|n't|cannot|no longer|impossible|ruled out|forbidden|banned|closed|unavailable",
            r"|optional|may|might|could|would|if|unless|avoid\w*|refus\w*|cancel\w*|dropped|scrapped",
            r"|instead|rather)\b",
        ),]);
        if !forced.is_match(text) || barred.is_match(text) {
            return None;
        }
        if !musts.contains(&link) {
            musts.push(link);
        }
        promises.push(sentence);
    }
    // "Already promised" is about the named link, whose sentence was read.
    for sentence in promises {
        let spans: Vec<_> = re!(r"\balready\b")
            .find_iter(page.seen_in(sentence.clone()))
            .map(|m| sentence.start + m.start()..sentence.start + m.end())
            .collect();
        for span in spans {
            page.cross(span);
        }
    }
    // "The least cost of a cable" is that of one link, not of them all.
    let single = re!([
        r"\b(?:cost|price) (?:of|for) (?:an?|one|any|each|either)(?: single)? (?:link|cable|pipe|line|road|bridge|edge|track|wire|tunnel|connection|canal)\b",
        r"\b(?:per|each) (?:link|cable|pipe|line|road|bridge|edge|track|wire|tunnel|connection|canal)\b[^.;]*\?",
    ]);
    if !found.ends.is_empty()
        || !mentions(&page, &net).is_empty()
        || single.is_match(page.seen())
        || !wants(&page, &outlay())
        || !measured_so(&page)
        || !one_unit(&mut page)
    {
        return None;
    }
    let rules = Rules {
        asks: cost,
        deny: re!([
            r"\bcounts? (?:as|for|double)\b",
            r"\b(?:two|2|three|separate|different) (?:[a-z]+ )?ways (?:to every|between)\b|\bdone with\b",
            r"\btogether\s*(?:[.;\n]|$)|\bin total ~|\bto every (?:other|~+) in [a-z~]+ (?:[a-z]+ )?ways\b",
            concat!(
                r"\b(?:longest|maximum|most expensive|dearest|one-way|directed|(?:one|a single|that|this",
                r"|given) direction|direction (?:shown|listed|given|stated|only)|how many (?:links|cables",
                r"|pipes|lines|roads|edges|connections|bridges)|number of (?:links|cables|pipes|lines|roads",
                r"|edges|connections|bridges)|which (?:links|cables|pipes|lines|roads|edges|bridges)|list the|",
                r"(?:need|does|do|may|must|can|should)(?:n't| not)(?: all)? be (?:connected|linked|joined|on",
                r"|part)|not (?:all|every) of|redundan\w*|backup|loop|ring|cycle|hub|charges?|leave out|left",
                r" out|not counted|cheaper|in pairs|at least two|budget of|afford|shortest|how far|paid for",
                r"|bought|already (?:exists?|connected|joined|linked|built|in place)|free|except)\b",
            ),
        ]),
        plain: re!([
            r"\b(?:connect|link|join) (?:all|every|each)\b|^minimum (?:spanning|budget|cost)\b",
            r"\b(?:any|each|every)\b.*\b(?:any|every|each|all)\b.*#|^from: ",
            r"\b(?:changing|passing|going|hopping|relaying) (?:at|through|via|over)\b",
            r"\b(?:connected|joined|linked|on one|common|supplied)\b.*(?:\b(?:network|circuit|system)\b|~)",
            r"\b(?:kruskal|prim)\b|^no ~ [a-z]+ (?:are|is) (?:possible|available|allowed)\b",
            concat!(
                r"^(?:so )?(?:(?:it|that|this|which|that one|(?:that|this) [a-z]+) )?(?:must|has to|have to",
                r"|will|is definitely|is already) (?:definitely |already |also )?(?:be )?(?:laid|built",
                r"|included|installed|flown|completed|finished|kept|chosen|used|in|going in|done)(?: (?:in",
                r"|part of) (?:the|any) [a-z]+| whatever (?:else )?(?:is chosen|happens)| in any case)?$",
            ),
            r"^(?:all )?(?:joined|wired|linked|tied) (?:by|into|together) [a-z ]+$",
            r"^are to be (?:interconnected|connected|joined|linked)$|^that every [a-z]+ is connected$",
            r"^it (?:must|has to) be (?:in|part of) the plan$|^that run included$|^including that [a-z]+$",
            r"^state its total cost(?: in [a-z]+)?$",
            concat!(
                r"^of (?:a|the) (?:set of [a-z]+|network|[a-z]+) (?:that )?(?:ties|links|joins|connects",
                r"|joining|connecting|linking|tying) all (?:the )?(?:~ )?[a-z]+(?: together)?$",
            ),
            concat!(
                r"^that (?:it is possible to go|(?:from|in) every [a-z]+ there is a connection)\b[a-z ]* ",
                r"(?:from|to) (?:any|every) [a-z]+(?: to (?:any|every))? ?~?(?: [a-z]+)?$",
            ),
            r"^of laying [a-z]+ between those pairs of [a-z]+ where it is possible is given below$",
            r"^links all ~ [a-z]+$|^tell me its total cost in #$|^of connecting all the [a-z]+$",
            r"^because the [a-z]+ is # (?:dug|ordered|paid|built|laid)$|^because it is #(?: [a-z]+)?$",
            r"^that (?:from|in) every [a-z]+ there is a connection to every ~ [a-z]+$",
            r"^that the [a-z]+ can spend$|^it costs so much$|^of connecting all ~ [a-z]+$",
            r"\ba set of [a-z]+ that connects\b|\bmeaning that [a-z]+ can get\b|\bwith changes if\b",
            r"\bchanging [a-z]+ in ~ [a-z]+ where they must\b",
        ]),
        known: re!([
            r"\b(do not|does not|don't) mind\b|[#~] [a-z]+ (need) [a-z ]+ so that\b",
            r"\b(can) be (only) between\b|\bfollowing [a-z]+ (only)\b",
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|can|could|may|might)(?: all| always| also|",
                r" each)?(?: be able to| end up| be| become)*(?: [a-z]+)? (?:get|reach\w*|walk|travel|drive|go",
                r"|communicate|exchange|talk|connect(?:ed)?|link(?:ed)?|join(?:ed)?|pass|tied|flow)\b",
            ),
            concat!(
                r"\b(can|could|may|might)(?: be| only| either)* (?:laid|built|pulled|put up|put|installed|dug",
                r"|made|strung|string|dig|run|build|make|placed|opened|lay|choose from)\b",
            ),
            r"#[^.;]{0,60}\b(must|has to|have to|needs to|need to|required)\b",
            r"\b(must|has to|have to|insists?|requires?|required)\b[^.;]{0,40}#",
            concat!(
                r"\b(only)(?: be)?(?: [a-z]+){0,2} (?:between|along|on the following|these|as follows|the",
                r" following|here|across|possible|where)\b",
            ),
            r"\bthe (only) (?:possible|feasible|permitted|allowed|[a-z]+s)\b",
            r"\b(permitted|allowed) (?:pairs|routes|links|cables|[a-z]+s)\b|\b(if need) be\b",
            r"\b(if|where|as) (needed)\b|\b(to) (?:be|get) (?:joined|linked|connected)\b",
            concat!(
                r"\b(can|could|may) be (?:re-?(?:laid|built|opened)|bought|had|ordered|provided|supplied",
                r"|chosen|used)\b",
            ),
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|can|could|may|might) (?:all )?be (?:on|part",
                r" of|in) (?:a|one|the same)(?: single)?(?: connected| common| joined-up)? (?:network|system",
                r"|grid|circuit)\b",
            ),
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|can|could|may|might)(?: be able to)+(?:",
                r" [a-z]+)? [a-z]+\b",
            ),
            concat!(
                r"\b(can|could|may|must be able to)(?: all)? (?:swim|sail|fly|flow|be (?:sent|passed|carried)",
                r"|signal|ride|cycle|send|move|run|spread|circulate)\b",
            ),
            r"\bwhere (?:they|it|one) (must|needs? to|has to|have to)\b",
            r"\bif (?:that|they|it|this) (?:is |are )?(needed|must|has to|have to)\b",
            r"\b(only) (?:if|where) (?:needed|necessary)\b",
            r"\b(must|has to|have to|needs? to|should) be able to\b",
            r"\b(can) [a-z]+ if (?:a|there is|they are)\b|[a-z]+ (only), at (?:these|the)\b",
            r"\b(given|if|when|while|provided|assuming)(?: that)? [^.;,#]{0,40}#",
            r"\b(given that) (?:this|that|the) [a-z]+ (?:is|has|must|will)\b",
            concat!(
                r"\b(so that) (?:one|link|it|pipe|cable|line|road|bridge|route|canal|wire) (?:is|will|goes|has",
                r"|must)\b",
            ),
            concat!(
                r"\b(so that) (?:all|every|each|any)\b[^.;]{0,80}\b(?:connected|linked|joined|reached|reach",
                r"|get to)\b",
            ),
            r"\b(must) (?:be |it |they |we |i )?(?:spent|spend|cost|pay|be spent|be paid)\b",
            concat!(
                r"\b(so that) [^.;]{0,50}?\b(?:get|reach|go|run|pass|travel|swim|flow|walk|drive|talk",
                r"|connection|exchange|connected|one (?:connected |single )?(?:network|system|grid))\b",
            ),
            concat!(
                r"\b(if) (?:necessary|(?:messages|one|you|people|there|it|they|that|two)(?: ~| of them| places",
                r"| points)? (?:can|could|is|are|helps?|exists?|needs?|has|have|travels?|gets?))\b",
            ),
        ]),
        free: &[],
        licence: re!([
            r"other|else|necessary|need be|needed|matter|directly|anything|possibl|connected",
            r"if (?:they|it) (?:must|can)|helps",
        ]),
        names: &net.places,
    };
    if !matches!(form, Form::Digits) || !sound(&page, &rules) {
        return None;
    }
    let mut parent: Vec<usize> = (0..net.places.len()).collect();
    let (mut total, mut joins) = (0u64, 0);
    // Promised links come first; the rest are taken cheapest first.
    let promised = musts.len();
    let mut order = musts;
    let mut rest: Vec<usize> = (0..net.links.len())
        .filter(|at| !order.contains(at))
        .collect();
    rest.sort_by_key(|at| net.links.get(*at).map(|link| link.2));
    order.extend(rest);
    for (rank, at) in order.into_iter().enumerate() {
        let &(a, b, cost) = net.links.get(at)?;
        let (a, b) = (root(&parent, a)?, root(&parent, b)?);
        if a != b {
            *parent.get_mut(a)? = b;
            joins += 1;
        }
        if a != b || rank < promised {
            total = total.checked_add(cost)?;
        }
    }
    (joins + 1 == net.places.len()).then(|| total.to_string())
}
