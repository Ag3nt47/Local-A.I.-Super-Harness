//! Round-robin tournaments: every pair met once, and the results are
//! rebuilt from the points each team ended with.

use super::gist::CLOSED;
use super::gist_league::AWARD;
use super::text::{self, among, group, Doc, Lexicon, Reader, Table};
use super::vet;
use std::sync::LazyLock;

const WORDS: Table = &[
    ("win|wins|won|victory|victories|winning|winner|winners", "W"),
    ("draw|draws|drawn|drawing|tie|ties|tied|level", "D"),
    // A reply instruction may say when the word for a draw applies.
    (
        "if nobody won|if no one won|if neither won|if neither side won|if neither team won|if there was no winner|if it was a draw|if it was drawn|if the match was drawn|if the game was drawn|if it ended level|if it finished level|if they drew|if it ended in a draw|if it was a tie",
        "",
    ),
    ("loss|losses|lose|loses|lost|defeat|defeats|losing|loser|losers", "L"),
    ("beat|defeated|overcame|won against", "beat"),
    ("lost to|was beaten by|were beaten by", "lostto"),
    ("drew with|drew against|tied with|drew", "drew"),
    ("nothing|no points|none|zero|nil", "0"),
    ("no|none of|nobody|no one|neither|neither side|neither team", "no"),
    ("point|points", "pts"),
    (
        "once|exactly once|just once|a single time|one time|only once|once only",
        "once",
    ),
    (
        "every other|each other|each of the others|each of the other|one another|all the others|all of the others|the others|everyone else|every pair|every pair of|each pair|each pair of|all pairs|all pairs of|the other|all the other",
        "all",
    ),
    ("round-robin|round robin|all-play-all", "rr"),
    // Two meetings per pair is a different tournament.
    ("home|away|twice|double|return", "twice"),
    ("match|matches|game|games|fixture|fixtures", "match"),
    ("between|versus|vs|v|against", "btw"),
    (
        "played|met|faced|plays|play|meet|meets|all played|all met|all faced|all play",
        "played",
    ),
    ("otherwise|or else|if not", "or"),
    ("outcome|result|happened|happen", "result"),
    ("how", "how"),
    ("end|ended|finish|turn out", "end"),
    ("respectively", "resp"),
    ("if", "if"),
    (
        "team|teams|side|sides|club|clubs|is|are|was|were|earns|earn|gets|get|receives|receive|scores|gives|give|awarded|given|worth|counts|for|each|every|both|of|in|with|on|had|have|has|final|finishing|total|totals|standings|table|tally|at the end|in the end|finished|ended up|ended on|ended with|stood|collected|scored|got|earned|took|did|does|there|when|its|their|it|single|a|an|the|as|to|by|then|read|reads|score|apiece",
        "",
    ),
];

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[WORDS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::REPLY, WORDS, text::BASE]));

pub(super) struct League {
    pub(super) n: usize,
    /// Points for a win, a draw and a loss.
    pub(super) points: [u32; 3],
    pub(super) totals: Vec<u32>,
    /// Known results: `(a, b, r)` with r = 0 when a won, 1 for a draw, 2 when b won.
    pub(super) known: Vec<(usize, usize, usize)>,
    /// A required number of drawn matches, when one is stated.
    pub(super) draws: Option<usize>,
}

/// What the question wants to know about a finished table.
pub(super) enum Ask {
    Match(usize, usize),
    Draws,
    Record(usize, usize),
}

pub(super) fn solve(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &CLUES)?;
    let n = doc.people.len();
    if !(3..=6).contains(&n) {
        return None;
    }
    let reader = |lexicon| Reader {
        people: &doc.people,
        values: &[],
        extra: &[],
        lexicon,
    };
    let mut league = League {
        n,
        points: [0; 3],
        totals: Vec::new(),
        known: Vec::new(),
        draws: None,
    };
    let (mut scored, mut listed, mut once, mut every) = (false, false, false, false);
    let mut ended: Vec<Option<u32>> = vec![None; n];
    let mut nouns: Vec<String> = Vec::new();
    for line in &doc.body {
        if line.quote.is_some() || !vet::met_once(&line.words) || vet::unreal(&line.words) {
            return None;
        }
        let said = reader(&CLUES).read(&line.words);
        if !text::speaks(&said, &[]) {
            return None;
        }
        // "When all six matches had been played, ..." only says when.
        let after = re!(r"^((?:\?[a-z]+ ){0,2})(\d\d?) match ((?:\?[a-z]+ )?)(?:played )?, ");
        let said = match after.captures(&said) {
            Some(caps)
                if text::count(group(&caps, 2)) == Some(n * (n - 1) / 2)
                    && text::unknown(caps.get(0)?.as_str())
                        .all(|word| word == "all" || text::harmless(word)) =>
            {
                said.get(caps.get(0)?.end()..)?.to_string()
            }
            _ => said,
        };
        if let Some(points) = scoring(&said).filter(|_| !scored) {
            (league.points, scored) = (points, true);
        } else if totals(&said, &mut ended) {
        } else if !league.fact(&said) {
            // The opening: everybody met everybody else once. It comes
            // before the points and the results.
            let others = format!("all {}", n - 1);
            let rest = said.replace(&others, "all");
            // "So each team played three matches" follows from the rest.
            let rest = rest.replace(&format!("played {} match", n - 1), "played");
            let early = !scored && ended.iter().all(Option::is_none) && league.known.is_empty();
            listed |= text::scene(&rest, n, &["played", "all", "once", "match", "which", "rr"])
                .filter(|_| early && league.draws.is_none())?;
            let has = |mark: &str| rest.split(' ').any(|t| t == mark);
            once |= has("once") || has("rr");
            every |= has("all") || has("rr");
            nouns.extend(text::unknown(&rest).map(str::to_string));
        }
    }
    league.totals = ended.into_iter().collect::<Option<Vec<u32>>>()?;
    if !(scored && listed && once && every) {
        return None;
    }
    let question = reader(&CLUES).read(doc.question.as_ref()?);
    let reply = reader(&REPLIES).read(&doc.reply);
    let team = |caps: &regex::Captures, at: usize| text::digit(group(caps, at)).filter(|t| *t < n);
    let all_matches = n * (n - 1) / 2;
    let drawn =
        re!(r"^howmany(?: (\d\d?))?(?: match)?(?: end)? D(?: \?([a-z]+))?$").captures(&question);
    let ask = if let Some(caps) = drawn {
        let counted = caps
            .get(1)
            .is_none_or(|m| text::count(m.as_str()) == Some(all_matches));
        let placed = caps.get(2).is_none_or(|m| text::member(m.as_str(), &nouns));
        if !(counted && placed) {
            return None;
        }
        Ask::Draws
    } else if let Some(caps) =
        re!(r"^howmany (?:match @(\d) (W|D|L)|(W|D|L) @(\d))$").captures(&question)
    {
        let which = caps.get(2).or(caps.get(3))?.as_str();
        let who = if caps.get(1).is_some() { 1 } else { 4 };
        Ask::Record(
            team(&caps, who)?,
            ["W", "D", "L"].iter().position(|w| *w == which)?,
        )
    } else {
        // Which match: two teams, and words that ask how it ended.
        let mut pair = Vec::new();
        let mut asks = false;
        for token in question.split(' ') {
            match token {
                "result" | "W" | "end" | "how" => asks = true,
                "which" | "who" | "match" | "btw" | "&" | "played" | "," | "or" | "D" => {}
                _ => pair.push(token.strip_prefix('@').and_then(text::digit)?),
            }
        }
        let [a, b] = pair.as_slice() else {
            return None;
        };
        // The reply is the winner's name, with a word for a drawn match.
        let has = |mark: &str| reply.split(' ').any(|t| t == mark);
        let known = reply.split(' ').all(|t| {
            [
                "W", "'s", "names", "that", ",", ";", "or", "1", "word", "D", "if", "match", "end",
                "no",
            ]
            .contains(&t)
        });
        // The word for a drawn match is given back as written, so it
        // must be the plain "draw".
        let drawn: Vec<&String> = doc
            .reply
            .iter()
            .filter(|word| reader(&REPLIES).read(std::slice::from_ref(*word)) == "D")
            .collect();
        let worded = drawn.iter().any(|word| *word == "draw")
            && drawn
                .iter()
                .all(|word| ["draw", "drawn", "draws"].contains(&word.as_str()));
        // "Which team won ...? Reply with the team's name": the question
        // may be what says whose name.
        let winner = has("W") || question.split(' ').any(|t| t == "W");
        if !(asks && a != b && known && worded && winner && has("or")) {
            return None;
        }
        Ask::Match(*a, *b)
    };
    if !matches!(ask, Ask::Match(..)) && !text::digits_only(&reply) {
        return None;
    }
    let seen = league.search(&ask)?;
    Some(match ask {
        Ask::Match(a, b) => match seen {
            0 => doc.people.get(a)?.clone(),
            1 => "draw".to_string(),
            _ => doc.people.get(b)?.clone(),
        },
        _ => seen.to_string(),
    })
}

// "A win earns 3 points, a draw 1 and a loss 0", or with each number
// before its result. A loss that is not mentioned earns nothing.
fn scoring(said: &str) -> Option<[u32; 3]> {
    let tokens: Vec<&str> = said
        .split(' ')
        .filter(|t| !["pts", ",", "&", ";", ":", "match", "(", ")"].contains(t))
        .collect();
    let result = |token: &str| ["W", "D", "L"].iter().position(|r| *r == token);
    let number = |token: &str| text::count(token).and_then(|k| u32::try_from(k).ok());
    let mut points = [None; 3];
    // "3 for a win, 1 for a draw; a loss earns 0": either may come first.
    for pair in tokens.chunks(2) {
        let [a, b] = pair else {
            return None;
        };
        let (which, value) = if result(a).is_some() { (a, b) } else { (b, a) };
        if points
            .get_mut(result(which)?)?
            .replace(number(value)?)
            .is_some()
        {
            return None;
        }
    }
    let [Some(win), Some(draw), loss] = points else {
        return None;
    };
    Some([win, draw, loss.unwrap_or(0)])
}

// "A 7, B 5 and C 3", or "A, B and C finished on 7, 5 and 3 respectively".
// The totals may also come a few teams at a time; each team gets one.
fn totals(said: &str, ended: &mut [Option<u32>]) -> bool {
    // A few plain words may lead in: "the standings: A 7, B 5".
    let lead = said.split(' ').take_while(|t| !t.starts_with('@')).count();
    let mut led = said.split(' ').take(lead);
    let known = |w: &str| text::harmless(w) && (among(AWARD, w) || among(CLOSED, w));
    let plain = |t: &str| [":", ","].contains(&t) || t.strip_prefix('?').is_some_and(known);
    if lead > 4 || !led.all(plain) {
        return false;
    }
    let tokens: Vec<&str> = said
        .split(' ')
        .skip(lead)
        .filter(|t| !["pts", ",", "&", ";", ":", "resp"].contains(t))
        .collect();
    let team = |token: &str| token.strip_prefix('@').and_then(text::digit);
    let number = |token: &str| text::count(token).and_then(|k| u32::try_from(k).ok());
    // Teams and numbers alternate, or all the teams come first.
    let half = tokens.len() / 2;
    let in_turn = tokens.get(1).is_some_and(|t| t.starts_with('@'));
    let mut read: Vec<(usize, u32)> = Vec::new();
    for at in 0..half {
        let pair = if in_turn {
            (tokens.get(at), tokens.get(half + at))
        } else {
            (tokens.get(2 * at), tokens.get(2 * at + 1))
        };
        let (Some(who), Some(value)) = pair else {
            return false;
        };
        let (Some(who), Some(value)) = (team(who), number(value)) else {
            return false;
        };
        read.push((who, value));
    }
    let teams: Vec<usize> = read.iter().map(|(who, _)| *who).collect();
    let fresh = teams
        .iter()
        .all(|who| ended.get(*who).is_some_and(Option::is_none));
    if half == 0 || tokens.len() % 2 == 1 || !text::distinct(&teams) || !fresh {
        return false;
    }
    for (who, value) in read {
        if let Some(slot) = ended.get_mut(who) {
            *slot = Some(value);
        }
    }
    true
}

impl League {
    // A result stated outright, such as "@0 beat @2" or "no match was drawn".
    fn fact(&mut self, said: &str) -> bool {
        let digit = |caps: &regex::Captures, at: usize| {
            text::digit(group(caps, at)).filter(|t| *t < self.n)
        };
        if let Some(caps) = re!(r"^@(\d) (beat|lostto|drew) @(\d)$").captures(said) {
            let (Some(a), Some(b)) = (digit(&caps, 1), digit(&caps, 3)) else {
                return false;
            };
            let result = ["beat", "drew", "lostto"]
                .iter()
                .position(|w| *w == group(&caps, 2));
            self.known.push((a, b, result.unwrap_or(1)));
            return a != b;
        }
        let level = re!(r"^(?:match btw )?@(\d) & @(\d) (?:match )?(?:end )?(?:drew|D)$");
        if let Some(caps) = level.captures(said) {
            let (Some(a), Some(b)) = (digit(&caps, 1), digit(&caps, 2)) else {
                return false;
            };
            self.known.push((a, b, 1));
            return a != b;
        }
        if re!("^no (?:match )?(?:end )?D$").is_match(said) {
            return self.draws.replace(0).is_none();
        }
        if let Some(caps) = re!(r"^= (\d) match (?:end )?D$").captures(said) {
            let stated = text::count(group(&caps, 1));
            return stated.is_some_and(|k| self.draws.replace(k).is_none());
        }
        false
    }

    // Tries every set of results and keeps what the question asks about;
    // all sets that fit must agree.
    pub(super) fn search(&self, ask: &Ask) -> Option<usize> {
        let pairs: Vec<(usize, usize)> = (0..self.n)
            .flat_map(|a| (a + 1..self.n).map(move |b| (a, b)))
            .collect();
        let mut state = State {
            league: self,
            ask,
            pairs,
            results: Vec::new(),
            scores: vec![0; self.n],
            budget: 200_000,
            seen: None,
            failed: false,
        };
        state.step();
        state.seen.filter(|_| !state.failed)
    }
}

struct State<'a> {
    league: &'a League,
    ask: &'a Ask,
    pairs: Vec<(usize, usize)>,
    results: Vec<usize>,
    scores: Vec<u32>,
    budget: u32,
    seen: Option<usize>,
    failed: bool,
}

impl State<'_> {
    fn step(&mut self) {
        let league = self.league;
        if self.failed || self.budget == 0 {
            self.failed = true;
            return;
        }
        self.budget -= 1;
        let Some(&(a, b)) = self.pairs.get(self.results.len()) else {
            return self.finish();
        };
        for result in 0..3 {
            let fixed = league.known.iter().all(|&(x, y, r)| {
                if (x, y) == (a, b) {
                    r == result
                } else if (x, y) == (b, a) {
                    2 - r == result
                } else {
                    true
                }
            });
            let (Some(for_a), Some(for_b)) =
                (league.points.get(result), league.points.get(2 - result))
            else {
                continue;
            };
            if !fixed {
                continue;
            }
            self.results.push(result);
            self.add(a, *for_a, b, *for_b, true);
            // A team's score is final after its match with the last team.
            let last = b + 1 == league.n;
            let a_fits = !last || self.scores.get(a) == league.totals.get(a);
            let b_fits = !(last && a + 2 == league.n) || self.scores.get(b) == league.totals.get(b);
            if a_fits && b_fits {
                self.step();
            }
            self.add(a, *for_a, b, *for_b, false);
            self.results.pop();
        }
    }

    fn add(&mut self, a: usize, for_a: u32, b: usize, for_b: u32, forward: bool) {
        for (team, points) in [(a, for_a), (b, for_b)] {
            if let Some(score) = self.scores.get_mut(team) {
                *score = if forward {
                    *score + points
                } else {
                    score.saturating_sub(points)
                };
            }
        }
    }

    fn finish(&mut self) {
        let drawn = self.results.iter().filter(|r| **r == 1).count();
        if self.league.draws.is_some_and(|d| d != drawn) {
            return;
        }
        let result = |(a, b): (usize, usize)| {
            let at = self.pairs.iter().position(|p| *p == (a.min(b), a.max(b)))?;
            let result = *self.results.get(at)?;
            Some(if a < b { result } else { 2 - result })
        };
        let answer = match *self.ask {
            Ask::Match(a, b) => result((a, b)),
            Ask::Draws => Some(drawn),
            Ask::Record(team, which) => (0..self.league.n)
                .filter(|other| *other != team)
                .map(|other| result((team, other)).map(|r| usize::from(r == which)))
                .sum(),
        };
        match (answer, self.seen) {
            (Some(now), None) => self.seen = Some(now),
            (Some(now), Some(first)) if now == first => {}
            _ => self.failed = true,
        }
    }
}
