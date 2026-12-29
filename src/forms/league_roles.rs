//! The league rules read by role: the points for each outcome, extra
//! points for a feat in one match, the order of the tie-breaks, and the
//! form of the reply.

use super::league::{amount, result, Feat, Key, Rules};
use super::read::{record_words, Page};
use super::roles::{goal_talk, head_count, idioms, json_reply, layout_talk, Shape, TURNS};
use super::words::CALENDAR;
use super::{count, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "ranking", "element", "place", "pair", "champions", "league", "table", "results",
    "standings", "home", "away", "team", "side", "club", "score", "points", "match", "season",
];

/// Words that would add a rule to the table or change the reply.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "win", "wins", "won", "winner", "winners", "winning", "victory", "victories", "draw",
    "draws", "drawn", "tie", "tied", "loss", "losses", "lose", "loses", "losing", "lost",
    "defeat", "defeats", "defeated", "beaten", "bonus", "extra", "additional", "consolation",
    "home", "away", "head-to-head", "fair", "cards", "deduct", "deducted", "deduction",
    "penalty", "forfeit", "forfeited", "abandoned", "walkover", "minus", "less", "ascending",
    "descending", "reverse", "reversed", "lowest", "least", "worst", "half", "double", "each",
    "every", "all", "both", "object", "objects", "keys", "then", "next", "after", "before",
    "fewer", "more", "most", "fewest", "higher", "lower", "better", "points", "goals", "names",
    "alphabetical", "alphabetically", "difference", "scored", "conceded", "against", "twice",
    "once", "shootout", "overtime", "margin",
];

#[rustfmt::skip]
const FORMAT_NOISE: &[&str] = &[
    "played", "at", "hyphen", "v", "left", "right", "each", "every", "all", "first", "then",
    "second", "last", "after", "before", "next", "goals", "home", "away", "three", "third",
    "points", "always",
];

#[rustfmt::skip]
const BONUS_NOISE: &[&str] = &[
    "bonus", "extra", "additional", "consolation", "also", "addition", "each", "any", "every",
    "all", "only", "exactly", "one", "top", "more", "then", "goals", "points", "if", "when",
    "whenever", "single", "still", "even",
];

#[rustfmt::skip]
const AWARD_NOISE: &[&str] = &[
    "each", "every", "both", "all", "when", "if", "points", "home", "away", "only", "whoever",
    "either",
];

#[rustfmt::skip]
const SCENE_NOISE: &[&str] = &[
    "each", "other", "every", "twice", "once", "all", "both", "home", "away", "one", "another",
    "double", "single", "others", "against",
];

#[rustfmt::skip]
const REPLY_MORE: &[&str] = &[
    "first-place", "top-placed", "starting", "leaders", "champions", "two-element", "two-item",
    "pair", "pairs", "each", "every", "all", "first", "last", "top", "bottom", "names",
    "points", "then", "two", "second", "order", "goals", "after", "next", "ordered", "best",
    "worst", "highest",
];

/// Words a sentence about the order of the table uses around its keys.
#[rustfmt::skip]
const RANK_WORDS: &[&str] = &[
    "top", "stands", "whoever", "at", "above", "according", "after", "again", "ahead", "all",
    "alphabet", "also", "any", "arrange", "before", "best", "better", "between", "bigger",
    "both", "break", "broken", "can't", "club", "clubs", "come", "comes", "compare", "compared",
    "criteria", "criterion", "decided", "determined", "does", "each", "earlier", "equal",
    "even", "every", "fewer", "finally", "finishing", "first", "followed", "following", "go",
    "goals", "goes", "greater", "has", "have", "help", "higher", "highest", "if", "is", "keys",
    "larger", "last", "lastly", "letter", "level", "list", "look", "lot", "lower", "more",
    "most", "must", "name", "names", "next", "not", "number", "one", "order", "ordered",
    "ordering", "other", "place", "placed", "point", "points", "position", "positions", "put",
    "rank", "ranked", "ranking", "rankings", "remaining", "resolved", "resort", "same",
    "second", "separate", "separated", "settled", "should", "side", "sides", "sort", "sorted",
    "sorting", "split", "standing", "standings", "still", "table", "team", "teams", "that",
    "them", "then", "there", "these", "third", "this", "tie", "tie-break", "tie-breaker",
    "tie-breakers", "tie-breaks", "tiebreak", "tiebreaker", "tied", "ties", "total", "turn",
    "two", "use", "used", "using", "well", "when", "where", "wins", "with",
];

/// A whole number or a number word.
macro_rules! some {
    () => {
        r"(\d{1,2}|one|two|three|four|five|six|seven|eight|nine|ten|a single|an?)"
    };
}

/// The words for a win, a draw and a loss, one group each.
macro_rules! outcome_word {
    () => {
        re!(r"(?i)\b(?:(win|wins|winner|winners|winning|victory|won|victor|beat|beats|beating)|(draw|draws|drawn|drawing|tie|ties|tied|stalemate)|(loss|losses|lose|loses|losing|loser|losers|lost|defeat|defeated|beaten))\b")
    };
}

fn number(word: &str) -> Option<i64> {
    match word.to_ascii_lowercase().as_str() {
        "a single" => Some(1),
        other => amount(other),
    }
}

pub(super) fn read_rules(doc: &Doc) -> Option<Rules> {
    let statements = doc.statements();
    let mut names = Vec::new();
    for row in &doc.rows {
        let (home, _, _, away) = result(row)?;
        names.extend([home, away]);
    }
    let mut page = Page::new(&statements, record_words(&names), RISK);
    page.knows(SUBJECT.iter().copied());
    // Sentences taken by one role are closed to the others.
    let mut owned = vec![false; page.len()];
    // The reply: pairs of name then points, the leader first.
    let mut shaped = false;
    for hit in page.all(re!(
        r#"\[\["[A-Za-z]{1,12}", ?\d{1,3}\](?:, ?\["[A-Za-z]{1,12}", ?\d{1,3}\])+\]|(?i:\[(?:team|club|side|name|team name|club name), ?(?:points|pts|point total|total points)\])|(?i:\b(?:[a-z]+(?:'s)? )?names? (?:and|then|followed by|,)(?: (?:its|their|the))?(?: total)? points\b)"#
    )) {
        shaped = true;
        *owned.get_mut(hit.at)? = true;
    }
    let backwards = statements.iter().any(|s| {
        re!(r"(?i)\b(?:bottom|last|worst|lowest)\b[a-z' -]{0,24}\b(?:first|to (?:the )?(?:top|first|best|highest))\b|\[(?:points|pts)[^\]]*\]|\bpoints (?:and|then|followed by) (?:the |its |their )?(?:team |club |side )?names?\b").is_match(s)
    });
    if !shaped || backwards {
        return None;
    }
    for at in 0..page.len() {
        if re!(r"\bJSON\b|(?i)\b(?:elements?|items?|pairs?)\b").is_match(page.text(at)) {
            *owned.get_mut(at)? = true;
        }
    }
    // How a line is laid out: the home side must be the one named first.
    let mut laid_out = false;
    for at in 0..page.len() {
        let text = page.text(at).to_ascii_lowercase();
        let parts = re!(
            r"\b(?:(?:home|away|visiting) (?:team|side|club|goals|score|points)|visitors|guests|hosts)\b"
        );
        if parts.find_iter(&text).count() < 2 {
            continue;
        }
        // "The home team comes first and so does its number of goals."
        if re!(r"^the home (?:team|side) (?:comes|is|stands|is named|is listed) first,? and the first number is the home (?:team|side)'s (?:goals|score)$").is_match(&text) {
            page.mark(at, 0, text.len());
            laid_out = true;
            *owned.get_mut(at)? = true;
            continue;
        }
        let host = re!(r"\bhome|\bhosts").find(&text)?.start();
        let guest = re!(r"\baway|\bvisit|\bguests").find(&text)?.start();
        // "The home side second, the visitors first" turns the line round.
        if re!(r"\b(?:second|last|right|after|behind)\b").is_match(text.get(host..guest)?) {
            return None;
        }
        page.all_in(at, re!(r"(?i)\bhome goals ?- ?away goals\b|\bhome ?- ?away\b|\b(?:(?:home|away|visiting) (?:team|side|club|goals|score|points)|visitors|guests|hosts)\b"));
        page.excuse(at, FORMAT_NOISE);
        laid_out = true;
        *owned.get_mut(at)? = true;
    }
    for hit in page.all(re!(r"(?i)\b(?:team|side|club) (?:named|listed|written|given|shown) first(?: (?:in|on) each line)? (?:played|plays|is|was) (?:at )?home\b|\bhome (?:team|side|club) (?:is |are |being )?(?:always )?(?:named|listed|written|given|shown|put|comes|goes|stands|first)(?: first)?\b")) {
        let first = hit.get(0)?.to_ascii_lowercase().contains("first");
        if !first {
            return None;
        }
        laid_out = true;
        *owned.get_mut(hit.at)? = true;
    }
    // What goal difference means, where it is spelled out.
    page.all(re!(
        r"(?i)\(?(?:goal difference (?:is|means|being|=) |i\.e\.,? |that is,? |meaning |= )?(?:goals )?(?:scored|for) (?:minus|less|-|take away) (?:goals )?(?:conceded|against)(?:, (?:bigger|higher|larger|more) is better)?\)?"
    ));
    // Extra points for a feat in one match.
    let mut bonuses = Vec::new();
    for at in 0..page.len() {
        if owned.get(at).copied()? {
            continue;
        }
        let scored = page.take_in(at, re!(concat!(
            r"(?i)\b(?:scor(?:es|ing|ed|e)|nets?|netting|hits?|bags?|registers?|gets?|manages?) (?:(?:at least|a minimum of|no fewer than) ",
            some!(),
            r"|(?:more than|over) ",
            some!(),
            r"|",
            some!(),
            r"(?: goals?| times)?(?: or more| or better|\+))(?: goals?)?"
        )));
        let lost = page.take_in(at, re!(concat!(
            r"(?i)\b(?:los(?:es|ing|e|t)|is beaten|beaten|is defeated|defeated|go(?:es)? down|falls?)(?: (?:a|the|its|their) (?:match|game))? by (?:(exactly|just|only|precisely) |(no more than|at most|up to) )?",
            some!(),
            r"(?: goals?| points?)?( or (?:fewer|less)(?: goals?| points?)?)?"
        )));
        let won = page.take_in(at, re!(concat!(
            r"(?i)\b(?:wins?|winning|won|beats?|beating)(?: (?:a|the|its|their) (?:match|game|opponents?))? by (?:(?:at least|a margin of at least) ",
            some!(),
            r"(?: goals?)?|",
            some!(),
            r"(?: goals?)? or more(?: goals?)?)"
        )));
        let feat = match (scored, lost, won) {
            (Some(hit), None, None) => {
                if let Some(over) = hit.get(2) {
                    Feat::Scored(number(over)?.checked_add(1)?)
                } else {
                    Feat::Scored(number(hit.get(1).or(hit.get(3))?)?)
                }
            }
            (None, Some(hit), None) => {
                let goals = number(hit.get(3)?)?;
                match (hit.has(2) || hit.has(4), hit.has(1)) {
                    (true, false) => Feat::LostBy(1, goals),
                    (false, _) => Feat::LostBy(goals, goals),
                    _ => return None,
                }
            }
            (None, None, Some(hit)) => Feat::WonBy(number(hit.get(1).or(hit.get(2))?)?),
            (None, None, None) => continue,
            _ => return None,
        };
        // Among several sums the bonus is the one called so.
        let mut extra = page.find(re!(
            r"(?i)\b(an?|one|\d{1,2}|two|three)(?: (?:extra|additional|bonus|consolation|losing|further|more|whole))* points?\b"
        ));
        extra.retain(|hit| hit.at == at);
        if extra.len() > 1 {
            extra.retain(|hit| {
                hit.get(0).is_some_and(|said| {
                    re!(r"(?i)extra|additional|bonus|consolation|losing|further|more")
                        .is_match(said)
                })
            });
        }
        let [extra] = extra.as_slice() else {
            return None;
        };
        page.mark(at, extra.start(), extra.end());
        bonuses.push((feat, amount(&extra.get(1)?.to_ascii_lowercase())?));
        page.all_in(at, re!(
            r"(?i)\b(?:win,? (?:lose )?or (?:lose|draw|not)|whatever the (?:result|outcome|score)|regardless of the (?:result|outcome)|whether (?:it|they) wins? or (?:loses?|not)|even (?:in defeat|if (?:it|they) loses?)|no matter the result|on top of (?:that|this)|in addition)\b"
        ));
        page.excuse(at, BONUS_NOISE);
        // The same sentence may go on to the points for each outcome.
        *owned.get_mut(at)? = page.find(outcome_word!()).iter().all(|hit| hit.at != at);
    }
    // How many teams and matches, and that each pair met.
    let mut teams = None;
    for at in 0..page.len() {
        let text = page.text(at);
        for c in re!(r"(?i)\b(\d{1,2}|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|fourteen|sixteen|eighteen|twenty)[ -](teams?|clubs?|sides?|matches|games|results|fixtures|lines)\b").captures_iter(text) {
            let (whole, noun) = (c.get(0)?, c.get(2)?.as_str().to_ascii_lowercase());
            // "If two teams are level" counts nothing.
            let levelling = re!(r"(?i)\b(?:same|equal|level|tied|tie)\b").is_match(text);
            if !page.is_unread(at, whole.start(), whole.end()) || levelling {
                continue;
            }
            let stated = usize::try_from(count(&c.get(1)?.as_str().to_ascii_lowercase())?).ok()?;
            if ["team", "club", "side"].iter().any(|n| noun.starts_with(n)) {
                if teams.replace(stated).is_some_and(|known| known != stated) {
                    return None;
                }
            } else if stated != doc.rows.len() {
                return None;
            }
            page.mark(at, whole.start(), whole.end());
        }
    }
    page.excuse_phrases(re!(r"(?i)\b(?:\d|five|six|seven|eleven)-a-side\b"));
    for at in page.places(re!(
        r"(?i)\b(?:each other|every other|one another|all the others|round[- ]robin)\b"
    )) {
        if !owned.get(at).copied()? {
            page.all_in(at, re!(r"(?i)\bhome and away\b"));
            page.excuse(at, SCENE_NOISE);
        }
    }
    // The points for each outcome, one outcome and one amount to a clause.
    let mut win: [Option<i64>; 2] = [None, None];
    let mut by_venue = false;
    let (mut draw, mut loss) = (None, None);
    let outcome = outcome_word!();
    let sum = re!(
        r"(?i)\b(?:(\d{1,2}|zero|one|two|three|four|five|six|an?(?: single)?) points?|(\d{1,2}|zero|one|two|three|four|five|six)|(none|nothing|nil|no points?))\b"
    );
    for at in 0..page.len() {
        if owned.get(at).copied()? {
            continue;
        }
        let text = page.text(at);
        let mut awarded = false;
        let mut start = 0;
        // A colon parts a heading from the rules, or an outcome from its sum.
        let mut cuts: Vec<(usize, usize)> = re!(r", | and |: ")
            .find_iter(text)
            .filter(|m| {
                // "If a match is drawn, each side gets one point."
                let lead = text.get(..m.start()).unwrap_or("");
                !(m.as_str() == ", "
                    && re!(r"(?i)^(?:if|when|whenever) [^,]*$").is_match(lead)
                    && outcome.is_match(lead)
                    && !sum.is_match(lead))
            })
            .filter(|m| {
                m.as_str() != ": "
                    || !text.get(..m.start()).is_some_and(|lead| {
                        let part = lead.rsplit(", ").next().unwrap_or(lead);
                        outcome.is_match(part)
                    })
            })
            .map(|m| (m.start(), m.end()))
            .collect();
        cuts.push((text.len(), text.len()));
        for (end, next) in cuts {
            let clause = text.get(start..end)?;
            let offset = start;
            start = next;
            let unread =
                |m: &regex::Match| page.is_unread(at, offset + m.start(), offset + m.end());
            let outcomes: Vec<regex::Captures> = outcome
                .captures_iter(clause)
                .filter(|c| c.get(0).is_some_and(|m| unread(&m)))
                .collect();
            let sums: Vec<regex::Captures> = sum
                .captures_iter(clause)
                .filter(|c| c.get(0).is_some_and(|m| unread(&m)))
                .collect();
            let ([what], [much]) = (outcomes.as_slice(), sums.as_slice()) else {
                continue;
            };
            let value = match much.get(1).or(much.get(2)) {
                Some(word) if word.as_str().to_ascii_lowercase().starts_with("a") => 1,
                Some(word) => count(&word.as_str().to_ascii_lowercase())?,
                None => 0,
            };
            // Losers who "go home with nothing" say nothing of the venue.
            page.all_in(at, re!(r"(?i)\bgo(?:es)? home\b"));
            let home = re!(r"(?i)\bhome\b")
                .find_iter(clause)
                .any(|m| page.is_unread(at, offset + m.start(), offset + m.end()));
            let away = re!(r"(?i)\b(?:away|on the road)\b").is_match(clause);
            let fresh = if what.get(1).is_some() {
                match (home, away) {
                    (true, true) => false,
                    (true, false) => {
                        by_venue = true;
                        win.first_mut()?.replace(value).is_none()
                    }
                    (false, true) => {
                        by_venue = true;
                        win.get_mut(1)?.replace(value).is_none()
                    }
                    (false, false) => {
                        win.get_mut(1)?.replace(value).is_none()
                            && win.first_mut()?.replace(value).is_none()
                    }
                }
            } else if home || away {
                false
            } else if what.get(2).is_some() {
                draw.replace(value).is_none()
            } else {
                loss.replace(value).is_none()
            };
            if !fresh {
                return None;
            }
            for m in [what.get(0)?, much.get(0)?] {
                page.mark(at, offset + m.start(), offset + m.end());
            }
            awarded = true;
        }
        if awarded {
            page.excuse(at, AWARD_NOISE);
            *owned.get_mut(at)? = true;
        }
    }
    let [Some(home_win), Some(away_win)] = win else {
        return None;
    };
    let (draw, loss) = (draw?, loss.unwrap_or(0));
    // Which side is at home matters only when it changes the points.
    if by_venue && !laid_out {
        return None;
    }
    let away = by_venue.then_some([away_win, draw, loss]);
    // The table is read best first: more points, more goals, a better
    // difference. Told the other way round it is another table.
    let turned = re!(
        r"(?i)\b(?:teams?|sides?|clubs?|champions?|leaders?|winners?|highest|table|points|goals|goals scored|difference),? last\b|\b(?:comes?|goes|is|are|be|placed|put|ranked|stands?) (?:last|lower|at the bottom)\b|\b(?:ranked|placed|put|stands?|comes?) below\b|\b(?:put|place|rank)\b[^.;,]*\b(?:lower|underneath|at the bottom)\b|\b(?:fewer|fewest|less|least|lower|lowest|smaller|smallest|worse|worst) (?:number of |total )?(?:goals? scored|points|goal difference|points difference)\b|\b(?:fewer|lower|smaller) number of goals\b|\bbottom (?:team|of the table) first\b|\blast (?:place )?to first\b|\bfrom (?:the )?(?:bottom|last|lowest)\b"
    );
    if statements.iter().any(|s| {
        turned.is_match(
            &re!(r"(?i)\b(?:away|second|visiting) (?:team|side|club) last\b").replace_all(s, ""),
        )
    }) {
        return None;
    }
    // The order of the table: each key where it is first named.
    let mut order: Vec<Key> = Vec::new();
    for at in 0..page.len() {
        if owned.get(at).copied()? {
            continue;
        }
        // Points and goals are spoken of elsewhere too.
        if !re!(r"(?i)\b(?:rank\w*|order\w*|sort\w*|first|then|next|level|equal|same|tied?|ties|tie-?break\w*|highest|most|top|above|decided?s?|separate\w*|better|higher|ahead|alphabet\w*|by|arrange\w*|list\w*|difference)\b|\(\d\)|^(?:(?:most|more|total|highest) )*(?:team |club )?(?:points?|goals?|wins|names?)\b").is_match(page.text(at)) {
            continue;
        }
        let hits = page.all_in(at, re!(
            r"(?i)\b(?:((?:goals?|points?|scor(?:e|ing))[- ](?:difference|differential)|goal margin)|(conceded (?:the )?(?:fewer|fewest|less|least)(?: goals)?|(?:fewer|fewest|least|lower) (?:goals )?(?:conceded|against|let in)|goals (?:conceded|against))|(goals (?:scored|for)|(?:more|most|higher|greater number of) goals(?: scored)?|scored (?:more|most|the most)(?: goals)?)|((?:number of |more |most |total )?(?:wins|victories)|(?:matches|games) won)|(alphabetical(?:ly)?(?: order)?(?: (?:by|of) (?:team |club )?names?)?|(?:by )?(?:team |club )?names?,?(?: from)? a(?: to |-)z|a(?: to |-)z|by (?:team |club )?name)|(points|pts))\b"
        ));
        if hits.is_empty() {
            continue;
        }
        for hit in &hits {
            let key = match (1..=6).find(|group| hit.has(*group))? {
                1 => Key::Difference,
                // "Then goals conceded" does not say which way.
                2 if !re!(r"(?i)\b(?:few|less|least|low)").is_match(hit.get(0)?) => {
                    let lead = page.text(at).get(..hit.start())?;
                    if re!(r"(?i)(?:\b(?:minus|less|and|against|take away|subtract(?:ing)?)|-|\u{2212})(?: the| total)? $").is_match(lead) {
                        continue;
                    }
                    return None;
                }
                2 => Key::Conceded,
                3 => Key::Scored,
                4 => Key::Wins,
                5 => Key::Name,
                _ => Key::Points,
            };
            if !order.contains(&key) {
                order.push(key);
            }
        }
        // Numbered keys: "(1) points; (2) goal difference".
        page.all_in(at, re!(r"\(\d\)"));
        // Nothing else in such a sentence may go unexplained.
        page.excuse(at, RANK_WORDS);
        page.denials_in(
            at,
            re!(r"(?i)\bif (?:that|this) does not (?:separate|split|part) them\b"),
        );
        // A part that names no key read here may be about another one.
        let text = page.text(at);
        let mut start = 0;
        let mut cuts: Vec<(usize, usize)> = re!(r"(?i),? then |, (?:and )?|; | and |: ")
            .find_iter(text)
            .map(|m| (m.start(), m.end()))
            .collect();
        cuts.push((text.len(), text.len()));
        for (end, next) in cuts {
            let keyed = hits
                .iter()
                .any(|hit| start <= hit.start() && hit.end() <= end);
            let by = re!(r"(?i)\b(?:by|on|with|has|have|scored|won|better|more|most|fewer)\b")
                .is_match(text.get(start..end)?);
            if !keyed && page.unknown(at, start, end) > usize::from(!by) {
                return None;
            }
            start = next;
        }
    }
    if order.first() != Some(&Key::Points) {
        return None;
    }
    if order
        .iter()
        .position(|k| *k == Key::Name)
        .is_some_and(|at| at + 1 != order.len())
    {
        return None;
    }
    if !json_reply(&mut page, Shape::Array) {
        return None;
    }
    names.sort_unstable();
    names.dedup();
    head_count(&mut page, names.len());
    goal_talk(
        &mut page,
        re!(r"(?i)\b(?:(?:final |closing |league )+(?:table|ranking)|standings)\b"),
    );
    page.excuse_phrases(re!(
        r"(?i)\beach (?:team )?(?:played|plays|play) (?:one match |once )?(?:against )?(?:every other team|every other|each other|all the others)\b|\b(?:every team played every other team|each pair of teams met) once\b|\bin ranking order\b|\bafter the (?:matches|games|results) below\b|\bwrite the final table\b|\bif (?:that|this) (?:does not|doesn't) (?:separate|split|settle|decide|part) (?:them|it|things)(?: either)?\b"
    ));
    idioms(&mut page);
    layout_talk(&mut page);
    page.excuse_phrases(re!(r"(?i)\bdraw(?:n|ing)? up\b|\b(?:are|with|here are) all (?:of )?(?:the|these|our|their) (?:results|matches|games|scores)\b"));
    for at in 0..page.len() {
        if owned.get(at).copied()? {
            page.excuse(at, REPLY_MORE);
        }
        page.excuse(at, TURNS);
        // No rule here turns on a day or a month.
        page.gloss(at, CALENDAR);
    }
    page.rest_is_idle().then_some(Rules {
        award: [home_win, draw, loss],
        away,
        bonuses,
        order,
        teams,
    })
}
