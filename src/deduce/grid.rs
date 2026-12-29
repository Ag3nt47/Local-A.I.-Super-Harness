//! Logic grids: a few people each take one different value from each of
//! one to three categories, with clues that tie people and values together.

use super::text::{self, group, Sentence};
use super::world::{self, Clue, Who};

/// One category: the verb that links a person to its values, any words
/// that follow the verb ("get to work"), its noun and its values.
struct Cat {
    verbs: Vec<String>,
    tail: String,
    noun: String,
    /// Values are ways of travelling, introduced with "by" or "on".
    travel: bool,
    values: Vec<String>,
}

struct Grid {
    cats: Vec<Cat>,
    /// What the people are called as a group, when the puzzle says.
    noun: String,
}

pub(super) fn solve(sentences: &[Sentence]) -> Option<String> {
    let (first, rest) = sentences.split_first()?;
    let caps = re!(
        r"^(?:(\w+) ([a-z]+) (?:- |\())?",
        names!(),
        r"(?: -|\))? each ([a-z].+)$"
    )
    .captures(first.text)?;
    let people = text::names(group(&caps, 3))?;
    let n = people.len();
    if caps
        .get(1)
        .is_some_and(|m| text::count(&m.as_str().to_ascii_lowercase()) != Some(n))
    {
        return None;
    }
    let mut cats = Vec::new();
    for part in re!(r"(?:,| -|\))? and each ").split(group(&caps, 4)) {
        cats.push(category(part, n)?);
    }
    // Further categories may follow in sentences of their own.
    let mut rest = rest;
    while let Some((next, after)) = rest.split_first() {
        let Some(caps) =
            re!("^Each (?:of them |person |one )?(?:also )?([a-z].+)$").captures(next.text)
        else {
            break;
        };
        cats.push(category(group(&caps, 1), n)?);
        rest = after;
    }
    let values: Vec<Vec<String>> = cats.iter().map(|c| c.values.clone()).collect();
    let all: Vec<&String> = values.iter().flatten().collect();
    let clash = all
        .iter()
        .enumerate()
        .any(|(i, a)| all.iter().skip(i + 1).any(|b| a == b));
    if clash || cats.len() > 3 {
        return None;
    }
    let grid = Grid {
        cats,
        noun: group(&caps, 2).to_string(),
    };
    let read = |clause: &str, subject: Option<Who>| grid.clause(clause, subject);
    let mut clues = Vec::new();
    for sentence in rest.iter().take_while(|s| !s.ask) {
        let line = text::canon(sentence.text, &people, &values);
        match text::compound(&line, None, 4, &read) {
            Some(clue) => clues.push(clue),
            None => break,
        }
    }
    let ask: Vec<String> = rest
        .get(clues.len()..)?
        .iter()
        .map(|s| text::canon(s.text, &people, &values))
        .collect();
    let [question, reply] = ask.as_slice() else {
        return None;
    };
    if clues.is_empty() {
        return None;
    }
    let size = grid.cats.len();
    if text::name_only(reply) {
        let (cat, value) = grid.fact(question.strip_prefix("who ")?)?;
        let who = world::decide(n, size, &clues, |w| w.holder(cat, value))?;
        return people.get(who).cloned();
    }
    if let Some(caps) = re!(
        say!(),
        r"a json object (?:whose keys are the (?:(\w+) )?names and whose values are (?:each )?",
        "|(?:mapping|that maps) each (?:name|person) to )",
        r"(?:one of )?(?:the words? |the [a-z]+ )?(#.+)$"
    )
    .captures(reply)
    {
        let stated = caps.get(1).map(|m| text::count(m.as_str()));
        let cat = listed(group(&caps, 2), n)?;
        if stated.is_some_and(|s| s != Some(n)) || !grid.asks_all(question, cat) {
            return None;
        }
        let chosen = world::decide(n, size, &clues, |w| {
            (0..n).map(|p| w.value(cat, p)).collect::<Option<Vec<_>>>()
        })?;
        let mut object = serde_json::Map::new();
        for (person, value) in people.iter().zip(chosen) {
            object.insert(
                person.clone(),
                grid.cats.get(cat)?.values.get(value)?.clone().into(),
            );
        }
        return serde_json::to_string(&object).ok();
    }
    // "What does X bring?" answered with the value itself.
    let (who, cat) = grid.asks_one(question)?;
    let noun = &grid.cats.get(cat)?.noun;
    let caps = re!(say!(), "(?:the |one |a single )?([a-z]+)(?: only| alone)?$").captures(reply)?;
    if grid.cats.get(cat)?.travel || ![noun.as_str(), "word"].contains(&group(&caps, 1)) {
        return None;
    }
    let value = world::decide(n, size, &clues, |w| w.value(cat, who))?;
    grid.cats.get(cat)?.values.get(value).cloned()
}

// A list such as "#0.0, #0.1 or #0.2" naming every value of one category.
fn listed(list: &str, n: usize) -> Option<usize> {
    let mut seen = 0u32;
    let mut cat = None;
    for part in text::split_list(list) {
        let caps = re!(r"^#(\d)\.(\d)$").captures(part)?;
        let here = text::digit(group(&caps, 1))?;
        if cat.is_some_and(|c| c != here) {
            return None;
        }
        cat = Some(here);
        seen |= 1 << text::digit(group(&caps, 2))?;
    }
    cat.filter(|_| seen == (1 << n) - 1)
}

// "get to work a different way - by bike, by car or on foot"
fn category(part: &str, n: usize) -> Option<Cat> {
    let caps =
        re!(r"^([a-z]+)((?: [a-z]+){0,3}?) a different ([a-z]+)(?: - |: | from | \(|, )(.+?)\)?$")
            .captures(part)?;
    let list = group(&caps, 4);
    let travel = text::split_list(list)
        .iter()
        .any(|p| p.starts_with("by ") || p.starts_with("on "));
    let values = text::options(list, &["a ", "an ", "the ", "by ", "on "])?;
    (values.len() == n).then(|| Cat {
        verbs: forms(group(&caps, 1)),
        tail: group(&caps, 2).trim().to_string(),
        noun: group(&caps, 3).to_string(),
        travel,
        values,
    })
}

// The forms a verb takes in clues: "brings", "bring", "brought".
fn forms(verb: &str) -> Vec<String> {
    const IRREGULAR: [[&str; 3]; 20] = [
        ["bring", "brings", "brought"],
        ["choose", "chooses", "chose"],
        ["get", "gets", "got"],
        ["take", "takes", "took"],
        ["have", "has", "had"],
        ["win", "wins", "won"],
        ["drink", "drinks", "drank"],
        ["eat", "eats", "ate"],
        ["wear", "wears", "wore"],
        ["keep", "keeps", "kept"],
        ["ride", "rides", "rode"],
        ["drive", "drives", "drove"],
        ["make", "makes", "made"],
        ["buy", "buys", "bought"],
        ["hold", "holds", "held"],
        ["grow", "grows", "grew"],
        ["read", "reads", "read"],
        ["speak", "speaks", "spoke"],
        ["teach", "teaches", "taught"],
        ["go", "goes", "went"],
    ];
    if let Some(row) = IRREGULAR.iter().find(|row| row.contains(&verb)) {
        return row.iter().map(|w| w.to_string()).collect();
    }
    let stems: Vec<&str> = match (
        verb.strip_suffix("ed"),
        verb.strip_suffix("es"),
        verb.strip_suffix('s'),
    ) {
        (Some(stem), ..) => vec![stem, verb.strip_suffix('d').unwrap_or(stem)],
        (_, Some(stem), Some(other)) => vec![stem, other],
        (_, _, Some(stem)) => vec![stem],
        _ => vec![verb],
    };
    let mut out = vec![verb.to_string()];
    for stem in stems {
        out.extend(
            ["", "s", "es", "d", "ed"]
                .iter()
                .map(|end| format!("{stem}{end}")),
        );
    }
    out
}

impl Grid {
    // A travel value named by its own verb or noun: "cycles", "the driver".
    fn mode(&self, word: &str) -> Option<(usize, usize)> {
        let wanted: &[&str] = match word {
            "cycle" | "cycles" | "cycled" | "bikes" | "biked" | "cyclist" => {
                &["bike", "bicycle", "cycle"]
            }
            "drive" | "drives" | "drove" | "driver" => &["car"],
            "walk" | "walks" | "walked" | "walker" => &["foot"],
            _ => return None,
        };
        let mut found = self
            .cats
            .iter()
            .enumerate()
            .filter(|(_, cat)| cat.travel)
            .filter_map(|(c, cat)| {
                Some((
                    c,
                    cat.values
                        .iter()
                        .position(|v| wanted.contains(&v.as_str()))?,
                ))
            });
        found.next().filter(|_| found.next().is_none())
    }

    // A word for the person who holds a value of this category: one of a
    // few general ones, or the category's own verb turned into a noun.
    fn agent(&self, cat: usize, word: &str) -> bool {
        const GENERAL: [&str; 4] = ["person", "owner", "holder", "user"];
        const TRAVEL: [&str; 6] = [
            "rider",
            "driver",
            "taker",
            "commuter",
            "traveller",
            "passenger",
        ];
        self.cats.get(cat).is_some_and(|cat| {
            let own = cat
                .verbs
                .iter()
                .any(|v| word.strip_suffix("er").or(word.strip_suffix('r')) == Some(v.as_str()));
            GENERAL.contains(&word) || own || (cat.travel && TRAVEL.contains(&word))
        })
    }

    // "brings #1.2", "goes on #0.3", "cycles": one person-to-value link.
    fn fact(&self, said: &str) -> Option<(usize, usize)> {
        if let Some(found) = self.mode(said) {
            return Some(found);
        }
        let caps = re!(r"^([a-z]+)((?: [a-z]+)*?)(?: (by|on))? #(\d)\.(\d)$").captures(said)?;
        let (verb, tail, link) = (group(&caps, 1), group(&caps, 2).trim(), group(&caps, 3));
        let (c, v) = (text::digit(group(&caps, 4))?, text::digit(group(&caps, 5))?);
        let cat = self.cats.get(c)?;
        let own = cat.verbs.iter().any(|w| w == verb) && tail == cat.tail;
        let bare = tail.is_empty();
        let fine = if cat.travel {
            let goes = [
                "go",
                "goes",
                "went",
                "travel",
                "travels",
                "travelled",
                "come",
                "comes",
                "came",
                "commute",
                "commutes",
                "commuted",
            ];
            let takes = [
                "take", "takes", "took", "ride", "rides", "rode", "use", "uses", "used", "catch",
                "catches",
            ];
            (!link.is_empty() && (own || (bare && goes.contains(&verb))))
                || (link.is_empty() && bare && takes.contains(&verb))
        } else {
            link.is_empty()
                && (own || (bare && ["has", "have", "had", "is", "was"].contains(&verb)))
        };
        fine.then_some((c, v))
    }

    // "soup or salad" after a shared verb, or whole alternatives.
    fn either(&self, said: &str) -> Option<Vec<(usize, usize)>> {
        let mut parts = said.split(" or ");
        let lead = parts.next()?;
        let head = lead.find('#').and_then(|at| lead.get(..at)).unwrap_or("");
        let mut out = vec![self.fact(lead)?];
        for part in parts {
            out.push(
                self.fact(part)
                    .or_else(|| self.fact(&format!("{head}{part}")))?,
            );
        }
        Some(out)
    }

    fn pred(&self, who: Who, said: &str) -> Option<Clue> {
        let has = |(cat, value): (usize, usize)| Clue::Has(who, cat, value);
        let none = |facts: Vec<(usize, usize)>| {
            Clue::All(facts.into_iter().map(|f| has(f).not()).collect())
        };
        if let Some(caps) =
            re!("^(?:does not|doesn't|did not|didn't|do not|don't|never) (.+)$").captures(said)
        {
            return Some(none(self.either(group(&caps, 1))?));
        }
        if let Some(caps) = re!("^(is|was) not (.+)$").captures(said) {
            return Some(none(self.either(&format!(
                "{} {}",
                group(&caps, 1),
                group(&caps, 2)
            ))?));
        }
        if let Some(caps) = re!("^neither (.+) nor (.+)$").captures(said) {
            return Some(none(vec![
                self.fact(group(&caps, 1))?,
                self.fact(group(&caps, 2))?,
            ]));
        }
        if let Some(caps) = re!("^(.+?) neither (.+) nor (.+)$").captures(said) {
            let link = |at: usize| self.fact(&format!("{} {}", group(&caps, 1), group(&caps, at)));
            return Some(none(vec![link(2)?, link(3)?]));
        }
        let facts = self.either(said)?;
        match facts.as_slice() {
            [one] => Some(has(*one)),
            // "A or B" is only clear-cut when both cannot hold at once.
            [first, ..] if facts.iter().all(|f| f.0 == first.0) => {
                Some(Clue::Any(facts.into_iter().map(has).collect()))
            }
            _ => None,
        }
    }

    fn clause(&self, clause: &str, subject: Option<Who>) -> Option<(Clue, Option<Who>)> {
        let digit = |caps: &regex::Captures, at: usize| text::digit(group(caps, at));
        if let Some(caps) = re!(r"^neither @(\d) nor @(\d) (.+)$").captures(clause) {
            let said = group(&caps, 3);
            let plain =
                !said.contains("not ") && !said.contains("n't ") && !said.contains("neither ");
            let both =
                [1, 2].map(|at| Some(self.pred(Who::Person(digit(&caps, at)?), said)?.not()));
            let [Some(a), Some(b)] = both else {
                return None;
            };
            return plain.then(|| (Clue::All(vec![a, b]), None));
        }
        if let Some(caps) =
            re!(r"^@(\d)'s ([a-z]+) (?:is|was) (not )?#(\d)\.(\d)$").captures(clause)
        {
            let (who, cat, value) = (
                Who::Person(digit(&caps, 1)?),
                digit(&caps, 4)?,
                digit(&caps, 5)?,
            );
            let fine = self
                .cats
                .get(cat)
                .is_some_and(|c| c.noun == group(&caps, 2));
            return fine.then(|| {
                (
                    Clue::Has(who, cat, value).when(caps.get(3).is_some()),
                    Some(who),
                )
            });
        }
        let mut readings = Vec::new();
        if let Some(caps) = re!(r"^@(\d) (.+)$").captures(clause) {
            readings.push((Who::Person(digit(&caps, 1)?), caps.get(2)?.as_str()));
        } else if let Some(caps) = re!(r"^#(\d)\.(\d) ([a-z]+) (.+)$").captures(clause) {
            // "The tram rider": a value followed by a word for a person.
            let word = group(&caps, 3);
            if self.agent(digit(&caps, 1)?, word) {
                readings.push((
                    Who::Holder(digit(&caps, 1)?, digit(&caps, 2)?),
                    caps.get(4)?.as_str(),
                ));
            }
        } else if let Some(caps) = re!("^the (cyclist|driver|walker) (.+)$").captures(clause) {
            let (cat, value) = self.mode(group(&caps, 1))?;
            readings.push((Who::Holder(cat, value), caps.get(2)?.as_str()));
        } else if let Some(caps) =
            re!(r"^the (?:one|person) with #(\d)\.(\d) (.+)$").captures(clause)
        {
            readings.push((
                Who::Holder(digit(&caps, 1)?, digit(&caps, 2)?),
                caps.get(3)?.as_str(),
            ));
        } else if let Some(caps) = re!("^(?:the ([a-z]+) (?:who|that)|whoever) (.+)$")
            .captures(clause)
            .filter(|caps| {
                caps.get(1)
                    .is_none_or(|m| text::member(m.as_str(), &self.noun))
            })
        {
            // "The one who cycles brings curry": try every place the
            // description could end.
            let said = caps.get(2)?.as_str();
            for (at, _) in said.match_indices(' ') {
                if let Some((cat, value)) = self.fact(said.get(..at)?) {
                    readings.push((Who::Holder(cat, value), said.get(at + 1..)?));
                }
            }
        } else {
            readings.push((subject?, clause));
        }
        let mut read = readings
            .into_iter()
            .filter_map(|(who, said)| Some((self.pred(who, said)?, Some(who))));
        read.next().filter(|_| read.next().is_none())
    }

    // "How does each person get to work?" or "Who brings which lunch?"
    fn asks_all(&self, question: &str, cat: usize) -> bool {
        let Some(cat) = self.cats.get(cat) else {
            return false;
        };
        let verb = |word: &str| cat.verbs.iter().any(|w| w == word);
        if let Some(caps) =
            re!("^who ([a-z]+)((?: [a-z]+)*?) (?:which ([a-z]+)|what)$").captures(question)
        {
            let noun = caps.get(3).is_none_or(|m| m.as_str() == cat.noun);
            return verb(group(&caps, 1)) && group(&caps, 2).trim() == cat.tail && noun;
        }
        re!(
            "^(?:how|what|which ([a-z]+)) (?:does|did) each (?:of (?:the )?)?([a-z]+) ",
            "([a-z]+)((?: [a-z]+)*)$"
        )
        .captures(question)
        .is_some_and(|caps| {
            let noun = caps.get(1).is_none_or(|m| m.as_str() == cat.noun);
            let each = text::member(group(&caps, 2), &self.noun);
            verb(group(&caps, 3)) && group(&caps, 4).trim() == cat.tail && noun && each
        })
    }

    // "Which lunch does @1 bring?" gives the person and the category.
    fn asks_one(&self, question: &str) -> Option<(usize, usize)> {
        let caps = re!(r"^(?:what|which ([a-z]+)) (?:does|did) @(\d) ([a-z]+)((?: [a-z]+)*)$")
            .captures(question)?;
        let mut fits = self.cats.iter().enumerate().filter(|(_, cat)| {
            cat.verbs.iter().any(|w| w == group(&caps, 3))
                && group(&caps, 4).trim() == cat.tail
                && caps.get(1).is_none_or(|m| m.as_str() == cat.noun)
        });
        let (cat, _) = fits.next().filter(|_| fits.next().is_none())?;
        Some((text::digit(group(&caps, 2))?, cat))
    }
}
