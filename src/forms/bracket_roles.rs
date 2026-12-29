//! The knockout rules read by role: who meets whom in each round, who
//! sits a round out, which score wins, who goes through on equal
//! scores, and the form of the reply.

use super::bracket::{Rules, Slot};
use super::read::{record_words, Page};
use super::roles::{
    closing_words, goal_talk, holds_phrase, idioms, layout_talk, REPLY_NOISE, TURNS,
};
use super::{count, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "compete", "competes", "speed", "climbing", "competed", "semifinal", "semifinals",
    "quarterfinal", "quarterfinals", "matchup", "prize", "title", "cup", "knockout", "final",
    "semi-final", "semi-finals", "quarter-final", "quarter-finals", "semis", "round", "rounds",
    "winner", "winners", "win", "won", "champion", "score", "scores", "scoring", "points",
    "pairing", "pairings", "heat", "draw", "seed", "seeded", "play",
];

/// Words that would add a rule to the knockout or change the reply.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "loses", "lose", "lost", "loser", "losers", "beaten", "eliminated", "third", "place",
    "playoff", "play-off", "replay", "rematch", "aggregate", "leg", "legs", "average", "total",
    "sum", "combined", "handicap", "bonus", "penalty", "deduct", "deducted", "minus", "plus",
    "extra", "double", "doubled", "half", "home", "away", "coin", "toss", "lots", "random",
    "reseed", "reseeded", "redraw", "redrawn", "remaining", "lowest", "highest", "previous",
    "earlier", "seed", "seeds", "rank", "ranks", "capitals", "uppercase", "lowercase", "json",
    "quotes", "margin", "swap", "swapped", "reverse", "reversed", "withdraw", "withdraws",
    "withdrawn", "walkover", "forfeit", "disqualified", "higher", "lower", "more", "fewer",
    "less", "larger", "smaller", "bigger", "greater", "quicker", "faster", "slower", "shorter",
    "longer", "better", "worse", "most", "least", "fewest", "best", "worst", "each", "every",
    "all", "both", "two", "round", "rounds", "bye", "byes",
];

#[rustfmt::skip]
const BYE_NOISE: &[&str] = &[
    "semifinal", "semifinals", "quarterfinal", "quarterfinals", "heat", "heats", "semi-final",
    "semi-finals", "quarter-final", "quarter-finals", "semis", "between", "then", "through",
    "reached", "stage", "last", "first", "one", "opening", "both", "each", "all", "two", "seed",
    "seeds", "rank", "ranks", "round", "bye", "byes", "only", "top", "straight", "directly",
    "preliminary", "first-round", "opening-round",
];

#[rustfmt::skip]
const DRAW_NOISE: &[&str] = &[
    "semifinal", "semifinals", "quarterfinal", "quarterfinals", "heat", "heats", "semi-final",
    "semi-finals", "quarter-final", "quarter-finals", "semis", "between", "through", "reached",
    "stage", "first", "second", "one", "two", "other", "then", "seed", "seeds", "rank", "ranks",
    "round", "opening", "each", "both", "all", "last", "three", "four", "while", "preliminary",
    "first-round", "second-round", "opening-round",
];

#[rustfmt::skip]
const FINAL_NOISE: &[&str] = &[
    "first", "second", "against", "semifinal", "semifinals", "quarterfinal", "quarterfinals",
    "heat", "heats", "semi-final", "semi-finals", "quarter-final", "quarter-finals", "semis",
    "between", "through", "reached", "stage", "seed", "two", "both", "each", "other", "then",
    "last", "all", "round", "rounds", "after", "once",
];

const SIZE_NOISE: &[&str] = &["seed", "seeds", "rank", "ranks", "all", "each", "last"];

#[rustfmt::skip]
const WIN_NOISE: &[&str] = &[
    "advances", "advance", "advanced", "progress", "progresses", "posts", "gave", "marks",
    "each", "every", "both", "all", "always", "round", "round's", "two", "only", "if", "then",
    "seed", "rank", "simply",
];

#[rustfmt::skip]
const TIE_NOISE: &[&str] = &[
    "advances", "advance", "advanced", "progress", "progresses", "set", "sets", "if", "when",
    "whenever", "two", "both", "exactly", "then", "each", "other", "seed", "rank", "all",
    "ever", "event", "case", "round", "one",
];

#[rustfmt::skip]
const TABLE_NOISE: &[&str] = &[
    "sets", "says", "that", "swum", "reached", "reach", "reaches", "gets", "shoot", "each",
    "every", "all", "including", "only", "two", "round", "rounds", "both", "even", "if", "seed",
    "rank", "but", "ignore", "ignored", "second", "third", "first", "last", "three", "one",
    "under",
];

const ASK_NOISE: &[&str] = &[
    "each", "both", "two", "all", "only", "first", "then", "last",
];

/// Words that set one side of a match against the other.
macro_rules! versus {
    () => {
        r"(?:(?:is |are |was |were |will be |gets |get )?(?:v|vs|v\.|vs\.|versus|(?:[a-z]{3,}(?:s|ed) )?against|plays against|played against|plays|played|play|faces|faced|face|meets|met|meet|takes on|took on|with|drawn against|drawn with|paired with|up against|drawn to play|to play|playing|facing|meeting))"
    };
}

/// What a round's match is called.
macro_rules! tie_noun {
    () => {
        r"(?:match|heat|tie|game|quarter-final|pairing|contest|race|bout|duel|round)"
    };
}

/// Rewrites, in place, how a side may be put so that one pattern reads
/// them all: "the third seed" as its number, "between A and B" as a match.
fn plain_sides(copy: &mut [u8]) {
    let mut edits: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    if let Ok(text) = std::str::from_utf8(copy) {
        for c in re!(
            r"(?i)\b(first|second|third|fourth|fifth|sixth|seventh|eighth)[ -]seed(?:ed [a-z]+)?\b"
        )
        .captures_iter(text)
        {
            let Some((word, whole)) = c.get(1).zip(c.get(0)) else {
                continue;
            };
            edits.push((word.start(), whole.end(), ordinal(word.as_str())));
        }
        // The same again for "... seed took on the third".
        for c in re!(concat!(
            r"(?i)\bseed ",
            versus!(),
            r" the (first|second|third|fourth|fifth|sixth|seventh|eighth)\b"
        ))
        .captures_iter(text)
        {
            if let Some(word) = c.get(1) {
                edits.push((word.start(), word.end(), ordinal(word.as_str())));
            }
        }
        for c in re!(
            r"(?i)\bbetween (?:the )?(?:@\d~*|(?:seed |rank )?\d{1,2}) (and) (?:the )?(?:@\d|(?:seed |rank )?\d{1,2}\b)"
        )
        .captures_iter(text)
        {
            if let Some(word) = c.get(1) {
                edits.push((word.start(), word.end(), b"vs.".to_vec()));
            }
        }
    }
    for (start, end, new) in edits {
        if let Some(span) = copy.get_mut(start..end) {
            span.fill(b'~');
            for (slot, byte) in span.iter_mut().zip(new) {
                *slot = byte;
            }
        }
    }
}

/// The digit an ordinal such as "third" stands for.
fn ordinal(word: &str) -> Vec<u8> {
    let list = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
    ];
    let at = list.iter().position(|w| word.eq_ignore_ascii_case(w));
    at.and_then(|at| u8::try_from(at).ok())
        .map(|at| vec![b'1' + at])
        .unwrap_or_default()
}

fn seed_at(hit: &super::read::Hit, a: usize, b: usize) -> Option<usize> {
    hit.get(a).or(hit.get(b))?.parse().ok()
}

pub(super) fn read_rules<'a>(doc: &Doc<'a>, size: usize) -> Option<Rules<'a>> {
    let statements = doc.statements();
    let rows = doc.rows.get(1..)?;
    let mut page = Page::new(&statements, record_words(rows), RISK);
    page.knows(doc.rows.first().copied());
    page.knows(SUBJECT.iter().copied());
    let mut pairs = Vec::new();
    let mut later = Vec::new();
    let mut joint = Vec::new();
    // "The winners of 1 v 8 and 4 v 5 meet": two sides at once.
    for hit in page.all(re!(r"(?i)\b(?:the )?(?:winners|victors|survivors) (?:of|from) (\d{1,2}) ?(?:v|vs|/|-|v\.|and|against) ?(\d{1,2}),? and (?:of |from )?(\d{1,2}) ?(?:v|vs|/|-|v\.|and|against) ?(\d{1,2})(?: (?:then|will|both|go on to|get to))? (?:meets?|met|plays?|played|faced?|contest(?:ed)?|fought|fight|(?:were|are) (?:paired|drawn together)|in (?:one|the (?:first|other|second)))\b")) {
        let seed = |group: usize| hit.get(group).and_then(|d| d.parse().ok());
        later.push([
            Slot::Winner(seed(1)?, seed(2)?),
            Slot::Winner(seed(3)?, seed(4)?),
        ]);
        joint.push((hit.at, hit.start(), hit.end()));
        page.excuse(hit.at, DRAW_NOISE);
    }
    // One side given as the winner of an earlier match between two seeds.
    let winners = page.all(re!(concat!(
        r"(?i)\b(?:(?:the )?(?:winner|victor|survivor)s? (?:of|from|in)|who(?:ever|mever)? (?:won|wins|came through|comes through|survives|survived|emerges from|gets through|got through)(?: from)?)(?: the)?(?: ",
        tie_noun!(),
        r")?(?: (?:between|of))? (?:seeds? |ranks? )?(\d{1,2})(?: (?:v|vs|v\.|vs\.|versus|against|and|&|/|-|plays|with) |/|-)(?:seed |rank )?(\d{1,2})\b(?: ",
        tie_noun!(),
        r"\b)?|\b(?:the )?(\d{1,2}) ?(?:/|-|v|vs|v\.) ?(\d{1,2}) (?:winner|victor|survivor)\b"
    )));
    if winners.len() > 8 {
        return None;
    }
    // A copy of the text with each such side cut down to one token.
    let mut copies: Vec<Vec<u8>> = statements.iter().map(|s| s.as_bytes().to_vec()).collect();
    for (at, start, end) in joint {
        copies.get_mut(at)?.get_mut(start..end)?.fill(b'~');
    }
    let mut refs: Vec<(usize, usize)> = Vec::new();
    for (k, hit) in winners.iter().enumerate() {
        let span = copies.get_mut(hit.at)?.get_mut(hit.start()..hit.end())?;
        span.fill(b'~');
        let digit = b'0' + u8::try_from(k).ok()?;
        match span {
            [first, second, ..] => {
                *first = b'@';
                *second = digit;
            }
            _ => return None,
        }
        refs.push((seed_at(hit, 1, 3)?, seed_at(hit, 2, 4)?));
    }
    for copy in &mut copies {
        plain_sides(copy);
    }
    // Each match: two sides with a word between that sets them against
    // each other.
    for (at, copy) in copies.iter().enumerate() {
        let Ok(copy) = std::str::from_utf8(copy) else {
            return None;
        };
        let pattern = re!(concat!(
            r"(?i)(?:^|[ (])(?:(@)(\d)~*|(?:seed |rank |no\. ?|number )?(\d{1,2})~*) ",
            versus!(),
            r" (?:the )?(?:(@)(\d)~*|(?:seed |rank |no\. ?|number )?(\d{1,2}))(?:[ ,.;:)~]|$)"
        ));
        let mut from = 0;
        while let Some(c) = pattern.captures_at(copy, from) {
            let whole = c.get(0)?;
            let side = |tag: usize, index: usize, seed: usize| -> Option<Slot> {
                if c.get(tag).is_some() {
                    let k: usize = c.get(index)?.as_str().parse().ok()?;
                    let (a, b) = *refs.get(k)?;
                    Some(Slot::Winner(a, b))
                } else {
                    Some(Slot::Seed(c.get(seed)?.as_str().parse().ok()?))
                }
            };
            let sides = [side(1, 2, 3)?, side(4, 5, 6)?];
            match sides {
                [Slot::Seed(a), Slot::Seed(b)] => pairs.push((a, b)),
                _ => later.push(sides),
            }
            let start = whole.start()
                + usize::from(
                    !whole.as_str().starts_with(['@', 's', 'r', 'n'])
                        && !whole.as_str().starts_with(|ch: char| ch.is_ascii_digit()),
                );
            let end = c
                .get(6)
                .map(|m| m.end())
                .or(c.get(5).map(|m| m.end()))
                .unwrap_or(whole.end());
            // A side put in words was cut down to a digit.
            let filler = copy.get(end..)?.bytes().take_while(|b| *b == b'~').count();
            let end = end + filler;
            page.mark(at, start, end);
            page.excuse(at, DRAW_NOISE);
            // The closing mark may open the next match.
            from = end;
        }
    }
    if pairs.len() + later.len() < 2 || pairs.len() + later.len() > 8 {
        return None;
    }
    // Won by scores, not by how often someone has won.
    if statements.iter().any(|s| {
        re!(r"(?i)\b(?:fewer|fewest|more|most|less|least) (?:wins|matches|games|rounds)\b")
            .is_match(s)
    }) {
        return None;
    }
    // Names of rounds and of the matches in them.
    page.all(re!(
        r"(?i)\b(?:round|stage) (?:one|two|three|1|2|3)\b|\b(?:semi-?final|quarter-?final|match|heat|tie|game) (?-i:[A-H])\b:?|\b(?:semi-?final|quarter-?final|match|heat|tie|game) [1-8](?::| is\b| has\b| sees\b| pits\b| will be\b|,| -)"
    ));
    // How many take part, as a count and as the range of seeds.
    for hit in page.all(re!(
        r"(?i)\b(?:seeded|seeds|seed|ranked|ranks|rank|seedings|numbered|rankings)(?: from| are| run| go)? 1 ?(?:to|through|-) ?(\d{1,2})\b"
    )) {
        if hit.get(1)?.parse::<usize>().ok()? != size {
            return None;
        }
        page.excuse(hit.at, SIZE_NOISE);
    }
    // Who sits the opening round out.
    let mut byes = Vec::new();
    let resting = page.all(re!(
        r"(?i)\b(?:(?:receives?|gets?|has|have|is given|are given|given|awarded|with|on)(?: an?)? byes?|byes?|skips?|sits? out|sat out|miss(?:es)?|go(?:es)? straight|advances? directly|(?:did|do|does) not have to [a-z]+ (?:in )?(?:a|the|the first|the opening) (?:heat|round|match|quarter-?final)|is exempt|are exempt|waits?|rests?|(?:enters?|joins?|starts?|comes? in) (?:at|in))\b"
    ));
    let mut rest_places: Vec<usize> = resting.iter().map(|hit| hit.at).collect();
    rest_places.dedup();
    for at in rest_places {
        let before = byes.len();
        for hit in page.all_in(at, re!(
            r"(?i)\b(top two|top-two|first two)(?: seeds| ranked| seeded)?\b|\b(top[- ](?:ranked|seeded|seed|rank)|first seed|number[- ]one seed|highest[- ]ranked|best[- ]ranked)\b|\b(\d{1,2})\b"
        )) {
            if hit.has(1) {
                byes.extend([1, 2]);
            } else if hit.has(2) {
                byes.push(1);
            } else {
                byes.push(hit.get(3)?.parse().ok()?);
            }
        }
        if byes.len() == before {
            return None;
        }
        page.excuse(at, BYE_NOISE);
    }
    // The count of entrants, where a number that matches it is still
    // unread; any other number left over is weighed with the rest.
    for at in 0..page.len() {
        let text = page.text(at);
        for c in re!(r"(?i)\b(four|five|six|seven|eight|nine|ten|eleven|twelve|sixteen|\d{1,2})[ -]([a-z]+)\b")
            .captures_iter(text)
        {
            let (whole, number, noun) = (c.get(0)?, c.get(1)?, c.get(2)?.as_str());
            let counted = [
                "round", "point", "second", "match", "game", "bye", "set", "minute", "leg",
            ];
            let stated = count(&number.as_str().to_ascii_lowercase())
                .and_then(|n| usize::try_from(n).ok());
            if stated == Some(size)
                && page.is_unread(at, whole.start(), whole.end())
                && !counted.iter().any(|c| noun.to_ascii_lowercase().starts_with(c))
            {
                // Joined by a hyphen, count and noun are one word.
                let joined = text.get(number.end()..).is_some_and(|t| t.starts_with('-'));
                let end = if joined { whole.end() } else { number.end() };
                page.mark(at, number.start(), end);
                page.excuse(at, SIZE_NOISE);
            }
        }
    }
    // The final: named with the two who come through to it.
    for at in 0..page.len() {
        let text = page.text(at).to_ascii_lowercase();
        let named = re!(r"\bfinal\b").find_iter(&text).any(|m| {
            !text
                .get(..m.start())
                .is_some_and(|lead| lead.ends_with("semi-") || lead.ends_with("quarter-"))
        });
        if named
            && re!(r"\b(?:winners?|victors?|survivors?|come through|comes through|came through)\b")
                .is_match(&text)
        {
            let more = re!(
                r"\d|\b(?:if|unless|not|never|only|again|twice|lose|loses|losers?|instead)\b|n't\b"
            );
            if !more.is_match(&text) {
                page.serve(at);
            }
            page.excuse(at, FINAL_NOISE);
        }
    }
    // On equal scores: the smaller or the larger seed number goes through.
    let mut smaller_seed: Option<bool> = None;
    // "The better seed, i.e. the lower number" says one thing twice.
    for hit in page.all(re!(
        r"(?i)\b(?:better|top|higher)[- ]?(?:seed|seeded|ranked|rank)?,? ?\(?(?:(?:i\.e\.|that is|meaning|so),? )?(?:the )?(?:(?:one|player|team|seed) with the )?(?:lower|smaller)(?:[- ]numbered| seed number| number| seed)\)?(?: seed)?"
    )) {
        smaller_seed = Some(true);
        page.excuse(hit.at, TIE_NOISE);
    }
    for hit in page.all(re!(
        r"(?i)\b(?:(smaller|lower|lowest|smallest)|(larger|higher|bigger|greater|highest|largest|biggest))(?: (?:seed|seeding|rank|ranking)(?:ed)? (?:number|no\.?|figure)|[- ]numbered(?: seed)?)\b|\b(?:(higher|better|top)|(lower|worse))[- ]?(?:seed|seeded|ranked)\b"
    )) {
        let smaller = hit.has(1) || hit.has(3);
        if smaller_seed.is_some_and(|known| known != smaller) {
            return None;
        }
        smaller_seed = Some(smaller);
    }
    let level = re!(
        r"(?i)\b(?:equal|same|level|ties?|tied|identical|draw|drawn|deadlock|dead heat|all square)\b"
    );
    let mut tie_stated = false;
    for at in 0..page.len() {
        if page.touched(at) && !page.all_in(at, level).is_empty() {
            tie_stated = true;
            page.excuse(at, TIE_NOISE);
        }
    }
    if smaller_seed.is_some() != tie_stated {
        return None;
    }
    // Which score wins: every comparing word left must say the same.
    let mut higher_wins: Option<bool> = None;
    let win = re!(
        r"(?i)\b(?:wins?|winning|won|goes through|go through|advances?|progress(?:es)?|goes to|is put through|prevails?|settled|decided|through)\b"
    );
    for hit in page.all(re!(
        r"(?i)\b(?:(higher|more|larger|bigger|greater|highest|most|biggest|largest|greatest)|(lower|fewer|less|smaller|quicker|faster|shorter|lowest|fewest|least|quickest|fastest|shortest|smallest))\b"
    )) {
        let higher = hit.has(1);
        if higher_wins.is_some_and(|known| known != higher) || !win.is_match(page.text(hit.at)) {
            return None;
        }
        higher_wins = Some(higher);
        page.excuse(hit.at, WIN_NOISE);
    }
    let higher_wins = higher_wins?;
    // What is counted may be a word of the knockout itself: "more legs".
    let measure = page.find(re!(r"(?i)\b(legs|sets|games|holes|rounds|marks|points)\b"));
    for hit in measure {
        let named = statements.iter().any(|s| {
            hit.get(1).is_some_and(|noun| {
                ["more ", "most ", "fewer ", "fewest "].iter().any(|lead| {
                    s.to_ascii_lowercase()
                        .contains(&format!("{lead}{}", noun.to_ascii_lowercase()))
                })
            })
        });
        if named {
            page.excuse_span(hit.at, hit.start(), hit.end());
        }
    }
    // What the table holds.
    for at in page.places(re!(r"(?i)\b(?:table|listed|shown|given|below|columns?)\b")) {
        page.excuse(at, TABLE_NOISE);
    }
    page.excuse_phrases(re!(
        r"(?i)\b(?:in|for|under|of) (?:each|every|that|the) round(?: (?:given|being [a-z]+|reached|played|(?:that )?(?:it|they|he|she|the [a-z]+) (?:reach(?:es|ed)?|plays?|played|gets? to|got to)))?\b|\b(?:each|every) (?:match|player|team|round)\b|\bincluding rounds (?:it|they|he|she) (?:did|do|does) not reach\b|\bincluding rounds an? [a-z]+ never (?:actually )?(?:gets to|reaches|reached|plays|played)\b|\b(?:whether or not (?:it|they|he|she) got that far|or would have [a-z]+, had (?:it|they|he|she) got that far)\b|\bthose [a-z]+ are simply unused\b|\bthe final column only matters for the two who got there\b"
    ));
    for hit in page.find(re!(r"(?i)\b(?:each|every) ([a-z]+)\b")) {
        if doc.rows.first().is_some_and(|h| {
            holds_phrase(
                &h.to_ascii_lowercase(),
                &hit.get(1).unwrap_or("").to_ascii_lowercase(),
            )
        }) {
            page.excuse_span(hit.at, hit.start(), hit.end());
        }
    }
    // "Use the semi column for the semi-finals": each column for its round.
    for hit in page.find(re!(r"(?i)^use the ([a-z]+) column for the ([a-z-]+)(?: and the ([a-z]+) column for the ([a-z-]+))?$")) {
        let alike = |a: usize, b: usize| match (hit.get(a), hit.get(b)) {
            (Some(column), Some(round)) => {
                round.to_ascii_lowercase().starts_with(&column.to_ascii_lowercase())
            }
            (None, None) => true,
            _ => false,
        };
        if alike(1, 2) && alike(3, 4) {
            page.excuse_span(hit.at, hit.start(), hit.end());
        }
    }
    // The reply: the champion alone, or with the one beaten in the final.
    let champion = |word: &str| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "champion" | "winner" | "victor" | "first"
        )
    };
    let mut reply = vec![true];
    let mut joiner: &'a str = "";
    let shown = page.all(re!(
        r"\b(?i:(champion|winner|victor|first|runner-up|loser|second|losing finalist|beaten finalist|finalist))( ?[/,;|>-] ?)(?i:(champion|winner|victor|first|runner-up|loser|second|losing finalist|beaten finalist|finalist))\b"
    ));
    let told = page.all(re!(
        r"(?i)\b(?:the )?(?:champion|winner|victor)(?:'s)?(?: name)?,? (?:then |followed by |and then )?(?:a |an |one )?(?:single )?(forward slash|slash|hyphen|dash|pipe|vertical bar|colon)(?: character)?,? (?:and )?(?:then |followed by )?(?:the )?(?:name of the )?(?:beaten finalist|losing finalist|runner-up|loser|finalist (?:who|that) lost)(?:'s)?(?: name)?\b"
    ));
    match (shown.as_slice(), told.as_slice()) {
        ([hit], []) => {
            let (first, second, gap) = (hit.get(1)?, hit.get(3)?, hit.get(2)?);
            let capital = |word: &str| word.starts_with(|c: char| c.is_ascii_uppercase());
            // In running prose only a tight mark makes a pattern of it.
            let lead = page.text(hit.at).get(..hit.start())?;
            let tight = (!gap.contains(' ') && gap != ",")
                || re!(r"(?i)\b(?:as|form|format|like|written|pattern)(?: the)?:? $")
                    .is_match(lead);
            if champion(first) == champion(second)
                || !(tight || (capital(first) && capital(second)))
            {
                return None;
            }
            reply = vec![champion(first), !champion(first)];
            joiner = gap;
            page.excuse(hit.at, ASK_NOISE);
        }
        ([], [hit]) => {
            reply = vec![true, false];
            joiner = match hit.get(1)?.to_ascii_lowercase().as_str() {
                "slash" | "forward slash" => "/",
                "hyphen" | "dash" => "-",
                "pipe" | "vertical bar" => "|",
                _ => ":",
            };
            page.excuse(hit.at, ASK_NOISE);
        }
        ([], []) => {}
        _ => return None,
    }
    let beaten = page
        .all(re!(
            r"(?i)\b(?:runners?-up|losing finalist|beaten finalist|loser|(?:loses|lost|lose|beaten|defeated)(?: in)? the final|second place|(?:finishes|comes|came|finished) second|(?:whom?|which [a-z]+) (?:did )?(?:they|he|she|it) beat(?: in the final)?)\b"
        ));
    // The one beaten is spoken of beside the champion or in a question;
    // "whoever came second is the one we want" is a rule of its own.
    if beaten.iter().any(|hit| {
        !re!(r"(?i)\b(?:champion|winner|victor|won|wins?|title|prize|first|beat)\b|^(?:and |then )?(?:who|whom|which|what|required)\b").is_match(page.text(hit.at))
    }) {
        return None;
    }
    let both = !beaten.is_empty();
    // The loser alone is asked for, or in the winner's place.
    if statements.iter().any(|s| {
        re!(r"(?i)^(?:task: |goal: |please |just |then |now )*(?:who|which|what|determine|find|state|give|name|work out|reply|send|tell|report|identify|goal|loser)\b.*\bloser\b|^goal: loser\b").is_match(s)
            && !re!(r"(?i)\b(?:won|wins?|winners?|champions?|victors?)\b[^.]*\bloser\b|\bloser'?s? of the final\b[^.]*\b(?:won|wins?|winners?|champions?|victors?)\b").is_match(s)
    }) {
        return None;
    }
    // "The loser of the final is the winner" is a rule of its own.
    if statements.iter().any(|s| {
        re!(r"(?i)\b(?:runners?-up|losers?|finalists?)(?: of the [a-z-]+)? (?:is|are|becomes?|gets?|counts?|goes|go|takes?|wins?|also|has|have)\b").is_match(s)
            && !re!(r"(?i)^(?:who|which|what|tell|find|say|name)\b").is_match(s)
    }) {
        return None;
    }
    // A question after the champion's number or score is another question.
    let asked = statements
        .iter()
        .any(|s| re!(r"(?i)\b(?:champion|winner|wins|won|win|title|victor)\b").is_match(s));
    let other = statements.iter().any(|s| {
        re!(r"(?i)\b(?:which|what) (?:seed|rank|number|score)\b|^how (?:many|much)\b|\b(?:by|and) how (?:many|much|far)\b|\b(?:seed|rank|ranking|score|points|time)(?: number)? of the (?:champion|winner)\b|\b(?:champion|winner)'s (?:seed|rank|ranking|score|points|time)\b").is_match(s)
    });
    if !asked || other {
        return None;
    }
    // The reply holds names and nothing else.
    for at in page.places(re!(r"(?i)^(?:please |then |just )?(?:reply|answer|respond|give|send|output|state|report|return|write|show|name)\b")) {
        let text = page.text(at);
        if re!(r"(?i)\b(?:scores?|points|times?|marks?|seeds?|numbers?|results?|path|rounds?|semi-?final\w*|quarter-?final\w*|heats?|matches|opponents?|json|both)\b").is_match(text) {
            return None;
        }
        if re!(r"(?i)\b(?:names?|champion|winner)\b").is_match(text) {
            page.excuse(at, REPLY_NOISE);
        }
    }
    closing_words(&mut page);
    goal_talk(
        &mut page,
        re!(
            r"(?i)\b(?:who (?:won|wins|takes?|took)|(?:which|what) [a-z-]+ (?:won|wins)|the (?:winner|champion|result) of|the (?:winner|champion)$|(?:state|give) (?:the name of )?the (?:overall )?(?:champion|winner))\b"
        ),
    );
    page.excuse_phrases(re!(
        r"(?i)^use the (?:time|score|mark)s? given$|\bboth [a-z]+ shoot the score shown\b|\b(?:every|each) [a-z]+'s (?:score|time|mark|points)\b|^draw$|\b[a-z]+ against each other\b|\bi've put everyone's score\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\bthe time (?:each [a-z]+ (?:sets|swims|runs|rows)|(?:swum|set|run|rowed) by each [a-z]+)\b|^(?:scoring: )?(?:in|for) (?:each|every) match,? (?:each|both|every) [a-z]+ (?:shoots?|posts?|gets?|scores?|records?|has|plays?) the (?:scores?|points|time|marks)\b[a-z ]* (?:for|in|under) (?:that|this|the) round$|^(?:reply|answer|respond) with (?:only |just )?the (?:[a-z]+ )?name(?: only| alone)?$|^(?:state|give|name) the (?:champion|winner) only(?:, by name)?$"
    ));
    page.excuse_phrases(re!(
        r"(?i)^the table (?:gives|shows|lists) (?:their|the) (?:[a-z]+ )?(?:times|scores|points)(?: in (?:seconds|minutes|points))?$"
    ));
    page.excuse_phrases(re!(
        r"(?i)^they have\b|^ignore the (?:marks|scores|points|times) for rounds (?:a|an|the) [a-z]+ did not reach$|^the (?:marks|scores|points|times)(?: for every round|,? in seconds,?)? are (?:given |listed |shown )?in the table$|\bwould (?:spell correctly|score|post|get)\b"
    ));
    // "In pairs" alone would say something about the matches.
    for at in page.places(re!(r"(?i)\bpairs\b[^.]*\d")) {
        page.gloss(at, &["pairs"]);
    }
    idioms(&mut page);
    layout_talk(&mut page);
    page.excuse_phrases(re!(
        r"(?i)\b(?:times?|scores?|points|marks)(?: are| is)?(?: all)? (?:given |listed |shown )?in (?:whole )?(?:seconds|minutes|points|metres|meters)\b"
    ));
    for at in 0..page.len() {
        page.excuse(at, TURNS);
        // Nothing but the name is wanted.
        if re!(r"(?i)^(?:please )?(?:reply|answer|state|give|name|send)\b.*\b(?:only|alone)\b")
            .is_match(page.text(at))
        {
            page.gloss(at, &["only", "alone", "by", "with"]);
        }
    }
    page.rest_is_idle().then_some(Rules {
        size,
        byes,
        pairs,
        later,
        higher_wins,
        smaller_seed,
        wants_both: both || !told.is_empty(),
        reply,
        joiner,
    })
}
