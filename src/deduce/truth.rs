//! Islanders who always tell the truth or always lie, sorted out from
//! what they say about each other; also the claims shared with the
//! single-culprit tool.

use super::text::{self, group, Sentence};

/// What a statement claims. People and statements are numbered from zero.
pub(super) enum Claim {
    /// The person is of the truthful kind (or, with `false`, the lying kind).
    Kind(usize, bool),
    /// The person did it.
    Did(usize),
    /// The statement at this index is true.
    True(usize),
    /// How many of the listed people are truthful lies in the range.
    Count(Vec<usize>, usize, usize),
    Not(Box<Claim>),
    All(Vec<Claim>),
    Any(Vec<Claim>),
    /// A spoken "or", which may or may not allow both sides at once.
    Or(Vec<Claim>),
}

impl Claim {
    pub(super) fn when(self, negated: bool) -> Claim {
        if negated {
            Claim::Not(Box::new(self))
        } else {
            self
        }
    }

    // `bits` holds the truthful people, or the true statements. With
    // `strict` a spoken "or" means exactly one side.
    pub(super) fn holds(&self, bits: u32, culprit: usize, strict: bool) -> bool {
        match self {
            Claim::Kind(who, honest) => (bits >> who & 1 == 1) == *honest,
            Claim::Did(who) => *who == culprit,
            Claim::True(at) => bits >> at & 1 == 1,
            Claim::Count(group, lo, hi) => {
                let honest = group.iter().filter(|who| bits >> **who & 1 == 1).count();
                (*lo..=*hi).contains(&honest)
            }
            Claim::Not(inner) => !inner.holds(bits, culprit, strict),
            Claim::All(list) => list.iter().all(|c| c.holds(bits, culprit, strict)),
            Claim::Any(list) => list.iter().any(|c| c.holds(bits, culprit, strict)),
            Claim::Or(list) => {
                let held = list
                    .iter()
                    .filter(|c| c.holds(bits, culprit, strict))
                    .count();
                if strict {
                    held == 1
                } else {
                    held >= 1
                }
            }
        }
    }
}

// `Name says: "..."` gives the speaker and the words without the full stop.
pub(super) fn spoken<'a>(sentence: &'a Sentence) -> Option<(&'a str, &'a str)> {
    let caps = re!(r#"^([A-Z][a-z]+)(?: (?:says|said|claims|states|declares|replies|adds))?[:,] "([^"]+?)[.!]?"$"#).captures(sentence.text)?;
    Some((caps.get(1)?.as_str(), caps.get(2)?.as_str()))
}

// "A and B" or "A or B" over claims, never a mixture of the two.
pub(super) fn joined(said: &str, atom: &dyn Fn(&str) -> Option<Claim>) -> Option<Claim> {
    if let Some(claim) = atom(said) {
        return Some(claim);
    }
    // "A but B" claims both, like "A and B".
    let said = &said.replace(" but ", " and ");
    let chain = |word: &str| -> Option<Vec<Claim>> {
        fn walk(
            said: &str,
            word: &str,
            atom: &dyn Fn(&str) -> Option<Claim>,
            depth: usize,
        ) -> Option<Vec<Claim>> {
            if let Some(claim) = atom(said) {
                return Some(vec![claim]);
            }
            for (at, _) in said.match_indices(word).take(6) {
                let (left, right) = (said.get(..at)?, said.get(at + word.len()..)?);
                if let (Some(first), true) = (atom(left), depth > 0) {
                    if let Some(mut rest) = walk(right, word, atom, depth - 1) {
                        rest.insert(0, first);
                        return Some(rest);
                    }
                }
            }
            None
        }
        walk(said, word, atom, 3)
    };
    match (chain(" and "), chain(" or ")) {
        (Some(all), None) => Some(Claim::All(all)),
        (None, Some(any)) => Some(Claim::Or(any)),
        _ => None,
    }
}

pub(super) fn kinds(sentences: &[Sentence]) -> Option<String> {
    let (first, rest) = sentences.split_first()?;
    let lower = first.text.to_ascii_lowercase();
    let caps = re!(
        r"^each of (?:the |these )?(\w+) [a-z]+ is either an? ([a-z-]+), ([a-z ]+), or an? ([a-z-]+), ([a-z ]+)$"
    )
    .captures(&lower)?;
    let n = text::count(group(&caps, 1))?;
    let honest = |said: &str| {
        let truth = re!("^(?:whose every statement is true|who always tells the truth|who only tells the truth|whose statements are (?:all|always) true)$");
        let lie = re!("^(?:whose every statement is false|who always lies|who only tells lies|whose statements are (?:all|always) false)$");
        match (truth.is_match(said), lie.is_match(said)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    };
    let roles = match (honest(group(&caps, 3))?, honest(group(&caps, 5))?) {
        (true, false) => [group(&caps, 2), group(&caps, 4)],
        (false, true) => [group(&caps, 4), group(&caps, 2)],
        _ => return None,
    };
    let [truthful, lying] = roles;
    if truthful == lying {
        return None;
    }
    // Role words become `#0.k` (one person) and `#1.k` (several);
    // k is 0 for the truthful kind and 1 for the lying kind.
    let values = [
        roles.map(str::to_string).to_vec(),
        roles.map(|r| format!("{r}s")).to_vec(),
    ];

    let talk: Vec<(&str, &str)> = rest.iter().map_while(spoken).collect();
    let mut people: Vec<String> = Vec::new();
    for (speaker, _) in &talk {
        if !people.iter().any(|p| p == speaker) {
            people.push(speaker.to_string());
        }
    }
    let quotes: Vec<Sentence> = talk
        .iter()
        .map(|(_, said)| Sentence {
            text: said,
            ask: false,
        })
        .collect();
    for name in text::gather_names(&quotes) {
        if !people.contains(&name) {
            people.push(name);
        }
    }
    if people.len() != n || !(2..=8).contains(&n) || talk.is_empty() {
        return None;
    }
    let mut rules = Vec::new();
    for (speaker, said) in &talk {
        let me = people.iter().position(|p| p == speaker)?;
        let line = text::canon(said, &people, &values);
        let claim = joined(&line, &|said| kind_claim(said, me, n))?;
        rules.push((me, claim));
    }
    // Exactly one way of sorting the people may fit, under either reading of "or".
    let sorted = |strict: bool| {
        let fits = |bits: &u32| {
            rules
                .iter()
                .all(|(me, claim)| claim.holds(*bits, 0, strict) == (bits >> me & 1 == 1))
        };
        let mut all = (0..1u32 << n).filter(fits);
        all.next().filter(|_| all.next().is_none())
    };
    let bits = sorted(false).filter(|bits| sorted(true) == Some(*bits))?;

    let ask: Vec<String> = rest
        .get(talk.len()..)?
        .iter()
        .map(|s| text::canon(s.text, &people, &values))
        .collect();
    let [question, reply] = ask.as_slice() else {
        return None;
    };
    let side = |token: &str| {
        token
            .strip_prefix("#1.")
            .and_then(text::digit)
            .filter(|k| *k < 2)
    };
    let pick = |role: usize| -> Vec<&str> {
        let of_role = |who: &usize| (bits >> who & 1 == 1) == (role == 0);
        (0..n)
            .filter(of_role)
            .filter_map(|who| people.get(who).map(String::as_str))
            .collect()
    };
    // "of the five", "of the five islanders", "of the islanders": a number
    // that is given must be the number of people.
    let scoped = |caps: &regex::Captures| {
        let first = caps.get(1).map(|m| text::count(m.as_str()));
        match (first, caps.get(2)) {
            (Some(stated), Some(_)) => stated == Some(n),
            (Some(Some(stated)), None) => stated == n,
            _ => true,
        }
    };
    if let Some(caps) =
        re!(r"^how many (?:of (?:them|us|(?:the |these )?(\w+)(?: ([a-z]+))?) )?are (#1\.\d)$")
            .captures(question)
            .filter(scoped)
    {
        let size = pick(side(group(&caps, 3))?).len();
        return text::digits_only(reply).then(|| size.to_string());
    }
    let caps = re!(
        r"^(?:who|which [a-z]+|which of (?:them|us|(?:the |these )?(\w+)(?: ([a-z]+))?)) are (#1\.\d)$"
    )
    .captures(question)
    .filter(scoped)?;
    let role = side(group(&caps, 3))?;
    let caps = re!(
        say!(),
        r"a json array of (?:(#1\.\d)' names|their names|the names(?: of (#1\.\d))?)",
        "(?:,? in alphabetical order|,? sorted alphabetically|,? alphabetically)$"
    )
    .captures(reply)?;
    let named = caps.get(1).or(caps.get(2)).map(|m| side(m.as_str()));
    if named.is_some_and(|other| other != Some(role)) {
        return None;
    }
    let mut chosen = pick(role);
    chosen.sort_unstable();
    text::json_array(&chosen)
}

// One statement about kinds, said by `me` among `n` people.
fn kind_claim(said: &str, me: usize, n: usize) -> Option<Claim> {
    let person = |token: &str| match token {
        "i" | "me" | "i am" | "mine" => Some(me),
        _ => token
            .strip_prefix('@')
            .and_then(text::digit)
            .filter(|p| *p < n),
    };
    let honest = |token: &str| match token {
        "0" => Some(true),
        "1" => Some(false),
        _ => None,
    };
    if let Some(caps) = re!(r"^(@\d|i) (?:is|am) (not )?#0\.(\d)$").captures(said) {
        let claim = Claim::Kind(person(group(&caps, 1))?, honest(group(&caps, 3))?);
        return Some(claim.when(caps.get(2).is_some()));
    }
    if let Some(caps) = re!(r"^(@\d) (?:(is lying|always lies|lies)|is telling the truth|always tells the truth|tells the truth)$").captures(said) {
        return Some(Claim::Kind(person(group(&caps, 1))?, caps.get(2).is_none()));
    }
    if let Some(caps) = re!(r"^(@\d|i) and (@\d|i) are (not )?(both )?#1\.(\d)$").captures(said) {
        let side = honest(group(&caps, 5))?;
        let pair = [1, 2].map(|at| person(group(&caps, at)));
        let [Some(a), Some(b)] = pair else {
            return None;
        };
        return Some(
            Claim::All(vec![Claim::Kind(a, side), Claim::Kind(b, side)])
                .when(caps.get(3).is_some()),
        );
    }
    let alike = |a: usize, b: usize, differ: bool| {
        let same = Claim::Any(vec![
            Claim::All(vec![Claim::Kind(a, true), Claim::Kind(b, true)]),
            Claim::All(vec![Claim::Kind(a, false), Claim::Kind(b, false)]),
        ]);
        (a != b).then(|| same.when(differ))
    };
    if let Some(caps) = re!(
        r"^(@\d|i) and (@\d|i) are (?:(not )?(?:of )?the same (?:kind|type|sort)(?: as each other)?",
        "|(?:of )?(different) (?:kinds|types|sorts)(?: from each other)?)$"
    )
    .captures(said)
    {
        let differ = caps.get(3).is_some() || caps.get(4).is_some();
        return alike(person(group(&caps, 1))?, person(group(&caps, 2))?, differ);
    }
    if let Some(caps) = re!(
        r"^(@\d|i) (?:is|am) (?:(not )?(?:of )?the same (?:kind|type|sort) as",
        r"|(?:of )?a (different) (?:kind|type|sort) (?:from|than|to)) (@\d|me|i am)$"
    )
    .captures(said)
    {
        let differ = caps.get(2).is_some() || caps.get(3).is_some();
        return alike(person(group(&caps, 1))?, person(group(&caps, 4))?, differ);
    }
    let everyone: Vec<usize> = (0..n).collect();
    if let Some(caps) = re!(
        r"^(exactly|only|at least|at most) (\w+) of (us(?: \w+)?|the \w+ of us|@\d(?:, @\d)*,? and @\d) (?:is|are) #[01]\.(\d)$"
    )
    .captures(said)
    .or_else(|| re!(r"^there (?:is|are) (exactly|only|at least|at most) (\w+) ()#[01]\.(\d) among us$").captures(said))
    {
        let k = text::count(group(&caps, 2))?;
        let whom = group(&caps, 3);
        let among = if whom.is_empty() || whom.contains("us") {
            // "of us five" must agree with the number of people.
            let mut extra = whom.split(' ').filter(|w| !["", "us", "the", "of"].contains(w));
            if extra.any(|word| text::count(word) != Some(n)) {
                return None;
            }
            everyone
        } else {
            let list: Option<Vec<usize>> = text::split_list(whom).into_iter().map(person).collect();
            list?
        };
        let size = among.len();
        if k > size || among.iter().enumerate().any(|(i, a)| among.iter().skip(i + 1).any(|b| a == b)) {
            return None;
        }
        // The count is of truthful people, so a count of liars is turned round.
        let (lo, hi) = match group(&caps, 1) {
            "exactly" | "only" => (k, k),
            "at least" => (k, size),
            _ => (0, k),
        };
        let (lo, hi) = if honest(group(&caps, 4))? { (lo, hi) } else { (size - hi, size - lo) };
        return Some(Claim::Count(among, lo, hi));
    }
    let caps = re!(r"^(?:(all|none|both) of us are|we are (all|both)) #1\.(\d)$").captures(said)?;
    let side = honest(group(&caps, 3))?;
    let word = caps.get(1).or(caps.get(2))?.as_str();
    if word == "both" && n != 2 {
        return None;
    }
    let wanted = if (word == "none") != side { n } else { 0 };
    Some(Claim::Count(everyone, wanted, wanted))
}
