//! A league table from match results, with bonus points and tie-breaks.

use super::read::{record_words, Hit, Page};
use super::vocab::league::{AWARD_WORDS, RANK_WORDS, REPLY_WORDS};
use super::{count, Doc, ASKING, LAYOUT_WORDS};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Points,
    Wins,
    Difference,
    Scored,
    Conceded,
    Name,
}

/// What a team must do in one match to earn extra points.
#[derive(Clone, Copy)]
enum Feat {
    /// Score at least this many goals.
    Scored(i64),
    /// Lose by a margin in this range.
    LostBy(i64, i64),
    /// Win by at least this margin.
    WonBy(i64),
}

struct Rules {
    /// Points for a win, a draw and a loss.
    award: [i64; 3],
    bonuses: Vec<(Feat, i64)>,
    order: Vec<Key>,
    teams: Option<usize>,
}

/// The verb and size of an extra award: one group for the amount.
macro_rules! gain {
    () => {
        r"(?:gets|earns|receives|picks up|is awarded|is given|collects|takes|gains|adds|wins|bags|pockets) (an?|one|\d{1,2}|two|three) (?:(?:extra|additional|bonus|consolation|losing|further|more) )*points?"
    };
}

/// The subject of an extra award.
macro_rules! team {
    () => {
        r"(?i)\b(?:(?:any|a|each|every) )?(?:team|side|club) (?:(?:that|which|who) )?"
    };
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows
        .first()
        .is_some_and(|row| row.contains('-') && re!(r"^\S.* \d{1,3}-\d{1,3} \S").is_match(row))
}

fn amount(word: &str) -> Option<i64> {
    match word.to_ascii_lowercase().as_str() {
        "a" | "an" => Some(1),
        "none" | "nothing" | "nil" | "no" => Some(0),
        other => count(other),
    }
}

/// The first group among several that matched, as a count.
fn first_count(hit: &Hit, groups: std::ops::RangeInclusive<usize>) -> Option<(usize, i64)> {
    groups
        .into_iter()
        .find_map(|g| hit.get(g).map(|word| (g, word)))
        .and_then(|(g, word)| Some((g, count(word)?)))
}

fn read_rules(doc: &Doc) -> Option<Rules> {
    let sentences = doc.sentences();
    let mut page = Page::new(
        &sentences,
        record_words(&doc.rows),
        &[
            "home", "away", "before", "last", "reverse", "bottom", "worst", "lowest",
        ],
    );
    // Points for each result: numbers and results pair off in order.
    let outcome = re!(
        r"(?i)\b(?:(wins?|winners?|winning|victory|won)|(draws?|drawn|tie|tied)|(loss|losses|loses?|losers?|losing|defeat|defeated|beaten))\b"
    );
    let number = re!(r"(?i)\b(?:\d{1,2}|one|two|three|four|five|six|zero|none|nothing|nil|no)\b");
    let (named, counted) = (page.find(outcome), page.find(number));
    let mut award = [None, None, None];
    let mut places = Vec::new();
    for at in 0..page.len() {
        let results: Vec<&Hit> = named.iter().filter(|hit| hit.at == at).collect();
        let numbers: Vec<&Hit> = counted.iter().filter(|hit| hit.at == at).collect();
        // A sentence that does not pair off is some other rule.
        let (Some(result), Some(number)) = (results.first(), numbers.first()) else {
            continue;
        };
        if results.len() != numbers.len() {
            continue;
        }
        let number_first = number.start() < result.start();
        for (i, (result, number)) in results.iter().zip(&numbers).enumerate() {
            // Each number sits beside its own result, never past the next.
            let (lead, trail) = if number_first {
                (number.start(), result.start())
            } else {
                (result.start(), number.start())
            };
            let next = if number_first {
                numbers.get(i + 1).map(|hit| hit.start())
            } else {
                results.get(i + 1).map(|hit| hit.start())
            };
            if lead >= trail || next.is_some_and(|n| trail >= n) {
                return None;
            }
            let slot = (1..=3).find(|g| result.has(*g))? - 1;
            if award.get(slot)?.is_some() {
                return None;
            }
            *award.get_mut(slot)? = Some(amount(number.get(0)?)?);
            page.mark(at, result.start(), result.end());
            page.mark(at, number.start(), number.end());
        }
        places.push(at);
    }
    if !places
        .iter()
        .any(|at| page.text(*at).to_ascii_lowercase().contains("point"))
    {
        return None;
    }
    for at in places {
        if !page.bag_in(at, &[], AWARD_WORDS, &[], 1) {
            return None;
        }
    }
    let award = [award[0], award[1], award[2].or(Some(0))];
    let award = [award[0]?, award[1]?, award[2]?];
    // Extra points for a feat in a single match.
    let mut bonuses = Vec::new();
    for hit in page.all(re!(concat!(
        team!(),
        r"(?:scores?|scoring|nets?|netting|gets?|bags?|hits?|manages?) (?:",
        num!(),
        r" or more|at least ",
        num!(),
        r"|more than ",
        num!(),
        r") goals?(?: in (?:a|one|the|any|a single|that) (?:single )?(?:match|game))?,? ",
        gain!()
    ))) {
        let (group, n) = first_count(&hit, 1..=3)?;
        let least = if group == 3 { n.checked_add(1)? } else { n };
        bonuses.push((Feat::Scored(least), amount(hit.get(4)?)?));
    }
    for hit in page.all(re!(concat!(
        team!(),
        r"(?:is |are )?(?:beaten|loses|losing|defeated|lost|goes down|going down)(?: a (?:match|game))? by (?:(?:exactly |only |just )?",
        num!(),
        r"( or (?:fewer|less))?|(?:no more than|at most|up to) ",
        num!(),
        r"|(a single))(?: goals?)?(?: in (?:a|one|the|any) (?:match|game))?,? ",
        gain!()
    ))) {
        let feat = if hit.has(4) {
            Feat::LostBy(1, 1)
        } else if let Some(most) = hit.get(3) {
            Feat::LostBy(1, count(most)?)
        } else {
            let n = count(hit.get(1)?)?;
            Feat::LostBy(if hit.has(2) { 1 } else { n }, n)
        };
        bonuses.push((feat, amount(hit.get(5)?)?));
    }
    for hit in page.all(re!(concat!(
        team!(),
        r"(?:wins|winning|won)(?: a (?:match|game))? by (?:",
        num!(),
        r" or more|at least ",
        num!(),
        r"|more than ",
        num!(),
        r")(?: goals?)?(?: in (?:a|one|the|any) (?:match|game))?,? ",
        gain!()
    ))) {
        let (group, n) = first_count(&hit, 1..=3)?;
        let least = if group == 3 { n.checked_add(1)? } else { n };
        bonuses.push((Feat::WonBy(least), amount(hit.get(4)?)?));
    }
    // The same awards with the reward said first: "... gets 1 bonus point
    // for scoring 3 or more goals in a match".
    for hit in page.all(re!(concat!(
        team!(),
        r"(?:also |then |further )?",
        gain!(),
        r" (?:for|when|if|whenever|each time|every time|by) (?:(?:it|they) )?(?:scores?|scoring|nets?|netting) (?:",
        num!(),
        r" or more|at least ",
        num!(),
        r"|more than ",
        num!(),
        r") goals?(?: in (?:a|one|the|any|a single|that) (?:single )?(?:match|game))?"
    ))) {
        let (group, n) = first_count(&hit, 2..=4)?;
        let least = if group == 4 { n.checked_add(1)? } else { n };
        bonuses.push((Feat::Scored(least), amount(hit.get(1)?)?));
    }
    for hit in page.all(re!(concat!(
        team!(),
        r"(?:also |then |further )?",
        gain!(),
        r" (?:for|when|if|whenever|each time|every time|by) (?:(?:it|they) )?(?:(?:is |are )?(?:beaten|defeated)|loses?|losing|goes down|going down)(?: a (?:match|game))? by (?:(?:exactly |only |just )?",
        num!(),
        r"( or (?:fewer|less))?|(?:no more than|at most|up to) ",
        num!(),
        r"|(a single))(?: goals?)?(?: in (?:a|one|the|any) (?:match|game))?"
    ))) {
        let feat = if hit.has(5) {
            Feat::LostBy(1, 1)
        } else if let Some(most) = hit.get(4) {
            Feat::LostBy(1, count(most)?)
        } else {
            let n = count(hit.get(2)?)?;
            Feat::LostBy(if hit.has(3) { 1 } else { n }, n)
        };
        bonuses.push((feat, amount(hit.get(1)?)?));
    }
    for hit in page.all(re!(concat!(
        team!(),
        r"(?:also |then |further )?",
        gain!(),
        r" (?:for|when|if|whenever|each time|every time|by) (?:(?:it|they) )?(?:wins?|winning)(?: a (?:match|game))? by (?:",
        num!(),
        r" or more|at least ",
        num!(),
        r"|more than ",
        num!(),
        r")(?: goals?)?(?: in (?:a|one|the|any) (?:match|game))?"
    ))) {
        let (group, n) = first_count(&hit, 2..=4)?;
        let least = if group == 4 { n.checked_add(1)? } else { n };
        bonuses.push((Feat::WonBy(least), amount(hit.get(1)?)?));
    }
    page.all(re!(r"(?i)^(?:on top of that|in addition|additionally|also|besides|furthermore|what is more|there is (?:also )?(?:one|an?|a single) (?:extra|additional|further|more|other|special) (?:rule|twist|wrinkle|condition)|one (?:extra|more|further) rule)[,:]? ?"));
    page.all(re!(r"(?i),? ?\b(?:whatever the result|regardless of the result|whatever the outcome|regardless of the outcome|win,? lose or draw|no matter the result|no matter what the result|even in defeat)\b"));
    // The ranking keys, in the order they are named.
    page.all(re!(r"(?i) ?\((?:that is,? |i\.e\.,? )?goals (?:scored|for) (?:minus|less|-) goals (?:conceded|against)\)"));
    let mut found: Vec<(usize, usize, Key)> = Vec::new();
    let ranking: Vec<usize> = (0..page.len())
        .filter(|at| {
            re!(r"(?i)\b(?:order|rank|sort|arrange|separated|split|tie-?break\w*|level|tied|placed|decided|ranked|ordered|sorted)\b")
                .is_match(page.text(*at))
        })
        .collect();
    for at in ranking {
        let kinds = [
            (
                Key::Difference,
                re!(r"(?i)\b(?:(?:better|superior|higher) )?goal[- ]difference\b"),
            ),
            (
                Key::Conceded,
                re!(
                    r"(?i)\b(?:(?:(?:fewest|fewer|least|lowest|most|more|highest|greater) )?goals (?:conceded|against)|(?:conceded|conceding|concedes|let in|letting in) (?:the )?(?:(?:fewest|fewer|least|lowest|most|more|highest|greater) )?goals)\b"
                ),
            ),
            (
                Key::Scored,
                re!(
                    r"(?i)\b(?:(?:(?:most|more|higher|fewest|fewer|least|lowest) )?goals (?:scored|for)|(?:scored|scoring|scores) (?:the )?(?:(?:most|more|higher|fewest|fewer|least|lowest) )?goals)\b"
                ),
            ),
            (
                Key::Wins,
                re!(
                    r"(?i)\b(?:(?:number of|most|total|more) )?(?:wins|matches won|games won|victories)\b"
                ),
            ),
            (
                Key::Name,
                re!(
                    r"(?i)\b(?:alphabetical(?:ly)?(?: order)?(?: (?:by|of|on) (?:team )?name)?|(?:team )?name,? (?:from )?(?-i:A) (?:to|-) (?-i:Z)|(?:team )?name,? (?:alphabetically|in alphabetical order)|(?-i:A) to (?-i:Z)(?: by name)?|(?:team )?name)\b"
                ),
            ),
            (
                Key::Points,
                re!(r"(?i)\b(?:(?:total|number of|total number of) )?points\b"),
            ),
        ];
        let mut any = false;
        for (kind, pattern) in kinds {
            for hit in page.all_in(at, pattern) {
                any = true;
                // A key inside brackets is an explanation that was not read.
                if page.text(at).get(..hit.start())?.trim_end().ends_with('(') {
                    return None;
                }
                // Conceding more, or scoring fewer, never puts a team higher.
                let lead = hit.get(0)?.to_ascii_lowercase();
                let wrong: &[&str] = match kind {
                    Key::Conceded => &["most", "more", "highest", "greater"],
                    Key::Scored => &["fewest", "fewer", "least", "lowest"],
                    _ => &[],
                };
                if lead.split(' ').any(|word| wrong.contains(&word)) {
                    return None;
                }
                let again = found.iter().any(|(_, _, k)| *k == kind);
                if again && kind != Key::Points {
                    return None;
                }
                if !again {
                    found.push((at, hit.start(), kind));
                }
            }
        }
        // A piece of a key left over means a key was not understood.
        let stray = page
            .find(re!(r"(?i)\b(?:goals?|scored|conceded|against|wins?|won|difference|victories|alphabetical(?:ly)?|number|fewer|fewest|least)\b"))
            .iter()
            .any(|hit| hit.at == at);
        if any && stray {
            return None;
        }
        if any && !page.bag_in(at, &[], RANK_WORDS, &[], 1) {
            // The keys were the whole sentence when nothing else is unread.
            let done = page.find(re!(r"[A-Za-z]+")).iter().all(|hit| hit.at != at);
            if !done {
                return None;
            }
        }
    }
    found.sort_by_key(|(at, start, _)| (*at, *start));
    let order: Vec<Key> = found.into_iter().map(|(_, _, key)| key).collect();
    if order.first() != Some(&Key::Points) {
        return None;
    }
    // The line layout, the size of the league and harmless set phrases.
    page.take(re!(r"(?i)\b(?:the )?home (?:team|side|club)?,? ?(?:then )?(?:the )?home goals ?(?:-|to|then) ?away goals,? ?(?:and )?(?:then )?(?:the )?away (?:team|side|club)\b"));
    // Said more loosely, the layout must still name home before away,
    // for the two sides and for the two halves of the score alike.
    for at in 0..page.len() {
        let lower = page.text(at).to_ascii_lowercase();
        let sides: Vec<&str> = re!(r"\b(?:home|away)\b")
            .find_iter(&lower)
            .map(|m| m.as_str())
            .collect();
        let in_order = matches!(
            sides.as_slice(),
            ["home", "away"] | ["home", "home", "away", "away"]
        );
        let fields = [
            LAYOUT_WORDS,
            &[
                "home", "away", "goal", "team", "side", "club", "score", "result", "hyphen",
                "dash", "match", "fixture",
            ],
        ]
        .concat();
        if in_order && page.bag_in(at, &["home", "away"], &fields, &[], 1) {
            break;
        }
    }
    // A count of teams, but not the "two teams" of a tie-break.
    let texts: Vec<&str> = (0..page.len()).map(|at| page.text(at)).collect();
    let sized = page.take_if(
        re!(concat!(
            r"(?i)\b",
            num!(),
            r"(?:-team|-club|-side| teams| clubs| sides| squads)\b"
        )),
        |hit| {
            let hyphened = hit.get(0).is_some_and(|text| text.contains('-'));
            hyphened
                || !re!(r"(?i)\b(?:level|tied|tie|equal|same|draw|drawn|both|between)\b")
                    .is_match(texts.get(hit.at).copied().unwrap_or(""))
        },
    );
    let teams = match sized {
        Some(hit) => Some(usize::try_from(count(hit.get(1)?)?).ok()?),
        None => None,
    };
    page.all(re!(r"(?i)\b[a-z]+-a-side\b"));
    // The reply: [team, points] pairs from the top of the table down.
    let shaped = page
        .take(re!(
            r"(?i)\[(?:team|name|side|club|team name), ?(?:points|pts|total|point total)\]"
        ))
        .is_some();
    let shown = match page.take(re!(r"\[\[.*\]\]")) {
        Some(hit) => {
            let example: Vec<(String, i64)> = serde_json::from_str(hit.get(0)?).ok()?;
            !example.is_empty()
        }
        None => false,
    };
    page.take(re!(r"(?i),? ?\b(?:from first(?: place)? to last|top of the table first|first place first|best first|from top to bottom|from the top down|in table order|in ranking order|in finishing order|leaders? first|top to bottom|first to last|from best to worst|(?:best|top|leading|highest|strongest|winning|first-placed)(?:[- ]placed)?(?: (?:team|side|club|one))? first|(?:ranked|ordered|sorted) from the top|in descending order of points|highest points first)\b"));
    let read = page
        .bag(
            &["json", "array|list"],
            &[ASKING, REPLY_WORDS].concat(),
            &[],
            1,
        )
        .is_some();
    ((shaped || shown) && read && page.settled()).then_some(Rules {
        award,
        bonuses,
        order,
        teams,
    })
}

#[derive(Default)]
struct Team<'a> {
    name: &'a str,
    points: i64,
    wins: i64,
    scored: i64,
    conceded: i64,
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let [win, draw, loss] = r.award;
    let mut teams: Vec<Team> = Vec::new();
    for row in &doc.rows {
        let c =
            re!(r"^([A-Za-z][A-Za-z0-9 .'&-]*?) (\d{1,3})-(\d{1,3}) ([A-Za-z][A-Za-z0-9 .'&-]*)$")
                .captures(row)?;
        // A score-like name would make the split of the line a guess.
        if re!(r" \d+-\d+ ").find_iter(row).count() != 1 {
            return None;
        }
        let (home, away) = (c.get(1)?.as_str().trim(), c.get(4)?.as_str().trim());
        let (hg, ag): (i64, i64) = (
            c.get(2)?.as_str().parse().ok()?,
            c.get(3)?.as_str().parse().ok()?,
        );
        if home.eq_ignore_ascii_case(away) {
            return None;
        }
        for (name, scored, conceded) in [(home, hg, ag), (away, ag, hg)] {
            let slot = match teams.iter().position(|t| t.name == name) {
                Some(i) => i,
                None => {
                    // The same name in another letter case is ambiguous.
                    if teams.iter().any(|t| t.name.eq_ignore_ascii_case(name)) {
                        return None;
                    }
                    teams.push(Team {
                        name,
                        ..Team::default()
                    });
                    teams.len() - 1
                }
            };
            let team = teams.get_mut(slot)?;
            team.points += match scored.cmp(&conceded) {
                std::cmp::Ordering::Greater => win,
                std::cmp::Ordering::Equal => draw,
                std::cmp::Ordering::Less => loss,
            };
            team.wins += i64::from(scored > conceded);
            for (feat, extra) in &r.bonuses {
                let done = match *feat {
                    Feat::Scored(least) => scored >= least,
                    Feat::LostBy(least, most) => (least..=most).contains(&(conceded - scored)),
                    Feat::WonBy(least) => scored - conceded >= least,
                };
                if done {
                    team.points += extra;
                }
            }
            team.scored += scored;
            team.conceded += conceded;
        }
    }
    if r.teams.is_some_and(|n| n != teams.len()) {
        return None;
    }
    let rank = |a: &Team, b: &Team| {
        let mut result = std::cmp::Ordering::Equal;
        for key in &r.order {
            result = result.then_with(|| match key {
                Key::Points => b.points.cmp(&a.points),
                Key::Wins => b.wins.cmp(&a.wins),
                Key::Difference => (b.scored - b.conceded).cmp(&(a.scored - a.conceded)),
                Key::Scored => b.scored.cmp(&a.scored),
                Key::Conceded => a.conceded.cmp(&b.conceded),
                Key::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
            });
        }
        result
    };
    teams.sort_by(rank);
    // Teams the stated order cannot separate leave the table undefined.
    if teams
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if rank(a, b).is_eq()))
    {
        return None;
    }
    let table: Vec<Value> = teams
        .iter()
        .map(|t| Value::Array(vec![Value::from(t.name), Value::from(t.points)]))
        .collect();
    serde_json::to_string(&table).ok()
}
