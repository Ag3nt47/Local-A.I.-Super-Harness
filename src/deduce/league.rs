//! Round-robin tournaments: every pair met once, and the results are
//! rebuilt from the points each team ended with.

use super::text::{self, group, Sentence};

struct League {
    n: usize,
    /// Points for a win, a draw and a loss.
    points: [u32; 3],
    totals: Vec<u32>,
    /// Known results: `(a, b, r)` with r = 0 when a won, 1 for a draw, 2 when b won.
    known: Vec<(usize, usize, usize)>,
    /// A required number of drawn matches, when one is stated.
    draws: Option<usize>,
}

/// What the question wants to know about a finished table.
enum Ask {
    Match(usize, usize),
    Draws,
    Record(usize, usize),
}

pub(super) fn solve(sentences: &[Sentence]) -> Option<String> {
    let [first, scoring, rest @ ..] = sentences else {
        return None;
    };
    let caps = re!(
        r"^(\w+) [a-z]+",
        aside!(),
        " (?:(?:each )?(?:played|met|faced) (?:(?:every|each) other(?: [a-z]+)?|each of the others|one another) ",
        "(?:exactly |just )?once(?: in a (?:round-robin )?(?:tournament|league))?",
        "|played a (?:single )?round-robin(?: tournament| league)?,? (?:in which|where) (?:each|every) pair ",
        "(?:of [a-z]+ )?(?:met|played)(?: each other)? (?:exactly |just )?once)$"
    )
    .captures(first.text)?;
    let teams = text::names(group(&caps, 2))?;
    let n = teams.len();
    if text::count(&group(&caps, 1).to_ascii_lowercase()) != Some(n) || !(3..=6).contains(&n) {
        return None;
    }
    let lower = scoring.text.to_ascii_lowercase();
    let caps = re!(
        r"^a win (?:earns|is worth|scores|gives|gets|counts for) (\d) points?, ",
        r"a draw (?:(?:earns|is worth|scores|gives|gets) )?(?:each side |each team |both sides |both teams |each )?(\d)(?: points?)?(?: each| apiece)?,? ",
        r"and a (?:loss|defeat) (?:(?:earns|is worth|scores|gives|gets) )?(\d|nothing|no points|none)(?: points?)?$"
    )
    .captures(&lower)
    .or_else(|| {
        re!(
            r"^(?:each |a )?[a-z]+ (?:gets?|earns?|receives?|scores?|is awarded|are awarded) (\d) points? for a win, ",
            r"(\d)(?: points?)? for a draw,? and (\d|nothing|no points|none)(?: points?)? for a (?:loss|defeat)$"
        )
        .captures(&lower)
    })?;
    let small = |at: usize| group(&caps, at).parse::<u32>().ok();
    let points = [small(1)?, small(2)?, small(3).unwrap_or(0)];

    // The totals, then any results given outright, then the question.
    let (table, rest) = rest.split_first()?;
    // "The final totals were A 7, B 5 ..." or "A finished with 7 points, B with 5 ...".
    let list = match re!(
        r"^(?:The )?(?:final |finishing )?(?:points )?(?:totals|standings|table|scores|points) (?:were|was|are|is|read):? (.+)$"
    )
    .captures(table.text)
    {
        Some(caps) => caps.get(1)?.as_str(),
        None => re!(r"^[A-Z][a-z]+ (?:finished|ended|ended up) (?:with|on) \d").find(table.text).map(|_| table.text)?,
    };
    let mut totals: Vec<Option<u32>> = vec![None; n];
    for part in text::split_list(list) {
        let caps = re!(
            r"^([A-Z][a-z]+)(?: finished| ended| ended up)?(?: with| on|:)? (\d{1,2})(?: points?)?$"
        )
        .captures(part)?;
        let team = teams.iter().position(|t| t == group(&caps, 1))?;
        let slot = totals.get_mut(team)?;
        if slot.replace(group(&caps, 2).parse().ok()?).is_some() {
            return None;
        }
    }
    let mut league = League {
        n,
        points,
        totals: totals.into_iter().collect::<Option<_>>()?,
        known: Vec::new(),
        draws: None,
    };
    let mut used = 0;
    for sentence in rest.iter().take_while(|s| !s.ask) {
        if !league.fact(&text::canon(sentence.text, &teams, &[])) {
            break;
        }
        used += 1;
    }
    let [question, reply] = rest.get(used..)? else {
        return None;
    };
    let question = text::canon(question.text, &teams, &[]);
    let reply = reply.text.to_ascii_lowercase();
    let team = |caps: &regex::Captures, at: usize| text::digit(group(caps, at)).filter(|t| *t < n);
    let ask = if let Some(caps) = re!(
        r"^(?:(?:what was the (?:outcome|result) of|who won|what happened in) the (?:match|game|fixture) between @(\d) and @(\d)",
        r"|what was the (?:outcome|result) when @(\d) (?:played|met|faced) @(\d))$"
    )
    .captures(&question)
    {
        let allows_draw = re!(
            say!(),
            "the (?:(?:winning [a-z]+'s|winner's) name|name of the (?:winning [a-z]+|winner))(?: only| alone)?,? ",
            "or (?:with )?(?:only |just )?the (?:single )?word draw",
            "(?: if (?:it|the match|the game) was (?:a draw|drawn))?$"
        )
        .is_match(&reply);
        if !allows_draw {
            return None;
        }
        let (a, b) = if caps.get(1).is_some() { (1, 2) } else { (3, 4) };
        Ask::Match(team(&caps, a)?, team(&caps, b)?)
    } else if re!("^how many (?:matches|games) (?:ended in a draw|were drawn|were draws|ended level)$").is_match(&question) {
        Ask::Draws
    } else {
        let caps = re!(r"^how many (?:matches|games) did @(\d) (win|draw|lose)$").captures(&question)?;
        let which = ["win", "draw", "lose"].iter().position(|w| *w == group(&caps, 2))?;
        Ask::Record(team(&caps, 1)?, which)
    };
    if !matches!(ask, Ask::Match(..)) && !text::digits_only(&reply) {
        return None;
    }
    if let Ask::Match(a, b) = ask {
        if a == b {
            return None;
        }
    }
    let seen = league.search(&ask)?;
    Some(match ask {
        Ask::Match(a, b) => match seen {
            0 => teams.get(a)?.clone(),
            1 => "draw".to_string(),
            _ => teams.get(b)?.clone(),
        },
        _ => seen.to_string(),
    })
}

impl League {
    // A result stated outright, such as "@0 beat @2" or "no match was drawn".
    fn fact(&mut self, said: &str) -> bool {
        let digit = |caps: &regex::Captures, at: usize| {
            text::digit(group(caps, at)).filter(|t| *t < self.n)
        };
        if let Some(caps) =
            re!(r"^@(\d) (beat|defeated|lost to|drew with|drew against) @(\d)$").captures(said)
        {
            let (Some(a), Some(b)) = (digit(&caps, 1), digit(&caps, 3)) else {
                return false;
            };
            let result = match group(&caps, 2) {
                "beat" | "defeated" => 0,
                "lost to" => 2,
                _ => 1,
            };
            self.known.push((a, b, result));
            return a != b;
        }
        if let Some(caps) =
            re!(r"^@(\d) and @(\d) drew(?: with each other| their match)?$").captures(said)
        {
            let (Some(a), Some(b)) = (digit(&caps, 1), digit(&caps, 2)) else {
                return false;
            };
            self.known.push((a, b, 1));
            return a != b;
        }
        if re!("^(?:no (?:match|game) (?:was drawn|ended in a draw|was a draw)|there were no draws|none of the (?:matches|games) (?:was|were) drawn)$").is_match(said) {
            return self.draws.replace(0).is_none();
        }
        if let Some(caps) = re!(r"^exactly (\w+) (?:match|matches|game|games) (?:was drawn|were drawn|ended in a draw|ended in draws)$").captures(said) {
            let stated = text::count(group(&caps, 1));
            return stated.is_some() && stated.is_some_and(|k| self.draws.replace(k).is_none());
        }
        false
    }

    // Tries every set of results and keeps what the question asks about;
    // all sets that fit must agree.
    fn search(&self, ask: &Ask) -> Option<usize> {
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
