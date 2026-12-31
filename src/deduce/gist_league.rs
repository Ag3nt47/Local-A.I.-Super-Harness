//! The second reading of round-robin tables: the teams, the points for
//! each result, the final totals and the match asked about are picked
//! out of whatever layout holds them.

use super::gist::{self, Stmt};
use super::league::{Ask, League};
use super::text::{self, Lexicon, Reader, Table};
use super::vet;
use std::sync::LazyLock;

const WORDS: Table = &[
    ("win|wins|won|w|victory|victories|winning|winner|winners|victor|victorious", "W"),
    ("d|draw|draws|drawn|drawing|tie|ties|tied|level|stalemate|drew|shared the points|share the points|shared the spoils", "D"),
    ("l|loss|losses|lose|loses|lost|defeat|defeats|losing|loser|losers|beaten", "L"),
    ("beat|defeated|overcame", "beat"),
    ("nothing|no points|none|zero|nil|no point", "0"),
    ("a point|a single point", "1 pts"),
    ("point|points|pts|pt", "pts"),
    (
        "once|exactly once|just once|a single time|one time|only once|once only|one match|one game|a single match|a single game|single",
        "once",
    ),
    (
        "every|each|everybody|everyone|all|every other|each other|one another|everybody else|everyone else|others|other|pair|pairs|else",
        "all",
    ),
    ("round-robin|round robin|all-play-all|robin", "rr"),
    ("home|away|twice|double|return|two-legged|legs|leg|second", "twice"),
    ("match|matches|game|games|fixture|fixtures|meeting|encounter|clash", "match"),
    ("between|versus|vs|v|against|and", "btw"),
    (
        "played|met|faced|facing|plays|play|meet|meets|playing|meeting|face|faces",
        "played",
    ),
    ("team|teams|side|sides|club|clubs", "team"),
    ("if|should|in case", "if"),
    ("not|never|no", "not"),
    ("neither|nor|nobody|no one", "no"),
    ("or|otherwise|or else", "or"),
    ("bonus|penalty|deducted|deduction|extra|additional|forfeit|abandoned|void|replay", "odd"),
    (
        "exactly|precisely|end|ended|ending|finish|finished|final|finally|season|standings|table|tally|totals|total|last|round|a|an|the|of|for|in|to|at|on|was|were|is|are|had|has|have|with|by|it|its|their|this|that|these|so|then|also|all told|when|after|each other",
        "",
    ),
];

// Words about points and tables that add nothing to the numbers.
pub(super) const AWARD: &str = "been here how they finished finishing those days january february march april june july august september october november december \
    gets get got getting gives give given giving gave earns earn earned earning \
    awarded awards award scores score scored scoring worth brings bring brought takes take took \
    receives receive received collects collected collect gained gains gain you we they each usual \
    know how works work whistle blew over standard normal traditional classic customary familiar league tournament group follows following read reads looked like as stood \
    showed shows and nothing sides both one apiece per match winner winners loser result reading \
    system rules were went out over done all my our ones place places they up there simply only";

// Words over a table: "Final standings", "Team | Points".
const HEADING: &str = "the a and in of at after final table tables tally standings standing total totals season league end \
    finish team teams club clubs side sides name point points pts score scores : , - |";

// Words for the contest itself.
const CONTEST: &str = "competition cup championship event weekend day year spring summer autumn winter \
    small little mini mini-league league tournament local regional school football hockey rugby netball \
    basketball volleyball chess cricket handball polo during over course single different own opponent \
    opponents every each only simple plain time times recall remember";

static READ: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::ASKER, WORDS, gist::REQUEST]));

// The points for a win, a draw and a loss, from numbers and result words
// that take turns: "3 for a win, 1 for a draw" or "win 3, draw 1, loss 0".
fn scoring(tokens: &[&str], n: usize) -> Option<[u32; 3]> {
    let mut marks: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| ["W", "D", "L"].contains(t) || t.parse::<u32>().is_ok())
        .collect();
    // "Group of 4: win 3, draw 1, loss 0" opens with the number of teams.
    if marks.len() % 2 == 1 && marks.first().and_then(|t| text::count(t)) == Some(n) {
        marks.remove(0);
    }
    if marks.len() % 2 == 1 || !(4..=6).contains(&marks.len()) {
        return None;
    }
    let mut points: [Option<u32>; 3] = [None; 3];
    for pair in marks.chunks(2) {
        let (number, result) = match pair {
            [a, b] if a.parse::<u32>().is_ok() => (a, b),
            [a, b] => (b, a),
            _ => return None,
        };
        let at = ["W", "D", "L"].iter().position(|r| r == result)?;
        let value = number.parse::<u32>().ok().filter(|v| *v <= 20)?;
        if points.get(at)?.is_some() {
            return None;
        }
        *points.get_mut(at)? = Some(value);
    }
    let [win, draw, loss] = points;
    let (win, draw, loss) = (win?, draw?, loss.unwrap_or(0));
    (win > draw && draw > loss).then_some([win, draw, loss])
}

/// Which side won a match, or that it was drawn, from the final totals.
pub(super) fn league(stmts: &[Stmt], names: &[String]) -> Option<String> {
    let n = names.len();
    if !(3..=5).contains(&n) || stmts.iter().any(|stmt| stmt.quote.is_some()) {
        return None;
    }
    let reader = Reader {
        people: names,
        values: &[],
        extra: &[],
        lexicon: &READ,
    };
    let mut totals: Vec<Option<u32>> = vec![None; n];
    let mut points = None;
    let mut pair: Option<(usize, usize)> = None;
    let (mut every, mut once) = (false, false);
    let mut replies: Vec<&Stmt> = Vec::new();
    let all_matches = n * (n - 1) / 2;
    let setting = gist::Scene {
        n,
        allowed: &["all", "rr", "once", "played", "team", "match", "btw"],
        numbers: &[n - 1, all_matches],
        story: false,
        deed: false,
    };
    for stmt in stmts.iter().filter(|stmt| !stmt.chat) {
        let asking = gist::requests(stmt);
        if !asking && (!vet::met_once(&stmt.words) || vet::unreal(&stmt.words)) {
            return None;
        }
        let read = gist::read(&reader, &stmt.words)?;
        let line = read.line.as_str();
        if gist::has(line, "twice") || gist::has(line, "odd") {
            return None;
        }
        let tokens: Vec<&str> = line.split(' ').filter(|t| !t.is_empty()).collect();
        let team = |token: &str| token.strip_prefix('@').and_then(text::digit);
        let teams: Vec<usize> = tokens.iter().filter_map(|t| team(t)).collect();
        // "A four-team league": the size of the group, not a score.
        let mut scores: Vec<u32> = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            let Ok(number) = token.parse::<u32>() else {
                continue;
            };
            // "A four-team league", "the other three", "three matches each":
            // sizes of the tournament, checked below, not scores.
            let next = tokens.get(at + 1).copied().unwrap_or("");
            let before = at
                .checked_sub(1)
                .and_then(|i| tokens.get(i))
                .copied()
                .unwrap_or("");
            let sizes = ["team", "match", "once"].contains(&next) || before == "all";
            if !sizes {
                scores.push(number);
            } else if ![1, n, n - 1, all_matches].contains(&(number as usize)) {
                return None;
            }
        }
        let results = tokens
            .iter()
            .filter(|t| ["W", "D", "L"].contains(t))
            .count();
        // The scoring and the table are read word by word; a setting is checked below.
        let plain = |word: &String| {
            !gist::risky(word) && (text::among(AWARD, word) || gist::told(stmts, stmt, word))
        };
        if !scores.is_empty() && !asking && !read.unread.iter().all(plain) {
            return None;
        }
        if !teams.is_empty() && !scores.is_empty() {
            // Final totals: every team named here is followed by its own number.
            if results > 0 || gist::has(line, "if") || gist::has(line, "not") || asking && stmt.ask
            {
                return None;
            }
            let mut current = None;
            let mut given = 0;
            for token in &tokens {
                if let Some(t) = team(token) {
                    if current.replace(t).is_some() {
                        return None;
                    }
                } else if let Ok(number) = token.parse::<u32>() {
                    let slot = totals.get_mut(current.take()?)?;
                    if slot.replace(number).is_some() {
                        return None;
                    }
                    given += 1;
                } else if ![
                    "pts", ",", ";", ":", "-", "(", ")", "btw", "team", "all", "match", "when",
                    "'s", "played",
                ]
                .contains(token)
                {
                    return None;
                }
            }
            if current.is_some() || given != teams.len() {
                return None;
            }
        } else if teams.is_empty() && results >= 2 && !scores.is_empty() && !asking {
            // The points for each result; the same statement may also say
            // that everybody met once.
            let kept: Vec<&str> = tokens
                .iter()
                .enumerate()
                .filter(|(at, t)| {
                    let next = tokens.get(at + 1).copied().unwrap_or("");
                    let sizes =
                        ["team", "match", "once"].contains(&next) && t.parse::<u32>().is_ok();
                    !sizes
                })
                .map(|(_, t)| *t)
                .collect();
            if points.replace(scoring(&kept, n)?).is_some() || gist::has(line, "not") {
                return None;
            }
            every |= gist::has(line, "all") || gist::has(line, "rr");
            once |= gist::has(line, "once") || gist::has(line, "rr");
        } else if let [a, b] = teams.as_slice() {
            // The match asked about: two teams and no numbers.
            let stray = tokens
                .iter()
                .any(|t| ["beat", "pts"].contains(t) || !asking && *t == "if");
            if a == b || stray || pair.replace((*a, *b)).is_some() || !gist::undenied(&stmt.words) {
                return None;
            }
            // "I can't recall how A against B went" asks as well, and "the row
            // for A against B was deleted" says which match is wanted.
            const GONE: &str = "row line entry record scoresheet scorecard card been result deleted missing lost unknown smudged illegible \
                unreadable blank torn erased score got gone here";
            let gone = !read.unread.is_empty() && read.unread.iter().all(|w| text::among(GONE, w));
            if !asking
                && !gone
                && !stmt
                    .words
                    .iter()
                    .any(|w| w == "I" || w.eq_ignore_ascii_case("we"))
            {
                return None;
            }
            // "I missed the game between A and B" asks for no more than its result.
            const SORRY: &str = "i we have can not could remember recall missed lost sheet score game match went turned out how the \
                ended finished find know do did am";
            let sorry = read
                .unread
                .iter()
                .all(|w| text::among(GONE, w) || text::among(SORRY, w));
            if asking || !sorry {
                replies.push(stmt);
            }
        } else if !teams.is_empty() && teams.len() != n {
            return None;
        } else if asking && teams.is_empty() {
            // "Format: each team plays each other team once" may sit under a heading.
            if results == 0 && scores.is_empty() {
                every |= gist::has(line, "all") || gist::has(line, "rr");
                once |= gist::has(line, "once") || gist::has(line, "rr");
            }
            replies.push(stmt);
        } else if tokens.iter().all(|t| ["team", "pts", ":", ","].contains(t))
            && read.unread.is_empty()
            && stmt
                .words
                .iter()
                .all(|w| text::among(HEADING, &w.to_ascii_lowercase()))
        {
            // The heading of a table: "Team | Points".
        } else {
            // The setting: who played whom, and how often.
            if !scores.is_empty() {
                return None;
            }
            // A later word on the matches or the points must be read in full.
            let bound = ["pts", "played", "match", "W", "D", "L", "beat"]
                .iter()
                .any(|t| tokens.contains(t));
            let whole = setting.admits(&reader, stmts, stmt, false)?;
            if bound
                && !whole
                && !stmt.opens
                && !read
                    .unread
                    .iter()
                    .all(|w| plain(w) || text::among(CONTEST, w))
            {
                return None;
            }
            every |= gist::has(line, "all") || gist::has(line, "rr");
            once |= gist::has(line, "once") || gist::has(line, "rr");
        }
    }
    let totals = totals.into_iter().collect::<Option<Vec<u32>>>()?;
    let (a, b) = pair?;
    if !(every && once) {
        return None;
    }
    // The reply: the winner's name, or a stated word for a drawn match.
    let request = gist::request(&reader, stmts, &replies);
    let request = match request {
        Some(request) => request,
        // "If it was drawn, say draw" is a condition only on the result.
        None => {
            let plain: Vec<Stmt> = replies
                .iter()
                .map(|stmt| Stmt {
                    words: stmt
                        .words
                        .iter()
                        .enumerate()
                        .filter(|(at, w)| {
                            // "If nobody won": the denial goes with its "if".
                            let lower = w.to_ascii_lowercase();
                            let near = at
                                .checked_sub(1)
                                .and_then(|i| stmt.words.get(i))
                                .is_some_and(|w| w.eq_ignore_ascii_case("if"));
                            let there = stmt
                                .words
                                .join(" ")
                                .to_ascii_lowercase()
                                .contains("if there was no winner");
                            !(["if", "should"].contains(&lower.as_str())
                                || ["nobody", "neither", "no"].contains(&lower.as_str())
                                    && (near || there))
                        })
                        .map(|(_, w)| w)
                        .cloned()
                        .collect(),
                    quote: None,
                    ask: stmt.ask,
                    opens: stmt.opens,
                    early: stmt.early,
                    chat: stmt.chat,
                })
                .collect();
            gist::request(&reader, stmts, &plain.iter().collect::<Vec<_>>())?
        }
    };
    let named =
        gist::has(&request, "names") || gist::has(&request, "W") || gist::has(&request, "team");
    // "The loser's name" is not the winner's.
    let loser = |w: &String| {
        text::among(
            "loser losers losing lost lose loses beaten defeated worse lower fewer",
            &w.to_ascii_lowercase(),
        )
    };
    if replies.iter().flat_map(|stmt| &stmt.words).any(loser) {
        return None;
    }
    let unfit = [
        "json", "arr", "obj", "num", "howmany", "keys", "alpha", "beat", "pts",
    ];
    if !named || unfit.iter().any(|mark| gist::has(&request, mark)) {
        return None;
    }
    let numbers = request.split(' ').filter_map(|t| t.parse::<usize>().ok());
    if numbers.into_iter().any(|k| k != 1) {
        return None;
    }
    // The word to give for a draw is the one the request spells out.
    const LEADS: [&str; 16] = [
        "word", "with", "say", "write", "reply", "answer", "respond", "output", "or", "just",
        "only", "print", "put", "return", "give", "simply",
    ];
    let mut drawn: Vec<&str> = Vec::new();
    for stmt in &replies {
        for (at, word) in stmt.words.iter().enumerate() {
            let before = at.checked_sub(1).and_then(|i| stmt.words.get(i));
            let led = before.is_some_and(|w| LEADS.contains(&w.to_ascii_lowercase().as_str()));
            let lower = word.to_ascii_lowercase();
            if led
                && ["draw", "tie", "drawn", "level"].contains(&lower.as_str())
                && !drawn.contains(&word.as_str())
            {
                drawn.push(word);
            }
        }
    }
    let [drawn] = drawn.as_slice() else {
        return None;
    };
    let league = League {
        n,
        points: points?,
        totals,
        known: Vec::new(),
        draws: None,
    };
    Some(match league.search(&Ask::Match(a, b))? {
        0 => names.get(a)?.clone(),
        1 => drawn.to_string(),
        _ => names.get(b)?.clone(),
    })
}
