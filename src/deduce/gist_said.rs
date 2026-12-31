//! The second reading of puzzles built from what people say: one
//! culprit among statements of which a known number are true, and
//! truth-tellers among liars.

use super::claim::{joined, Claim};
use super::gist::{self, Form, Stmt};
use super::text::{self, among, group, Lexicon, Reader, Table};
use super::vet;
use std::sync::LazyLock;

const SAYS: &str = "says said say claims claimed states stated declares declared replies replied \
    adds added remarks remarked insists insisted announces announced asserts asserted answers \
    answered responds responded tells told to you me us : , - that then statement 's reports \
    reported maintains maintained swears swore writes wrote notes noted when asked questioned \
    next finally lastly and i round around them each in turn";

/// Who speaks in a statement and what they say, quoted or after "Name:".
fn speech(stmt: &Stmt, people: &[String]) -> Option<(usize, Vec<String>)> {
    let person = |word: &String| people.iter().position(|p| p == word);
    let verb = |word: &String| among(SAYS, &word.to_ascii_lowercase());
    if let Some(quote) = &stmt.quote {
        let mut who = None;
        for word in &stmt.words {
            match person(word) {
                Some(p) if who.is_none() => who = Some(p),
                None if verb(word) => {}
                _ => return None,
            }
        }
        return Some((who?, quote.clone()));
    }
    let who = person(stmt.words.first()?)?;
    let mut at = 1;
    let mut led = false;
    while stmt.words.get(at).is_some_and(|w| verb(w) && w != "'s") {
        led |= ![",", "-", "then", "you", "me", "us"].contains(&stmt.words.get(at)?.as_str());
        at += 1;
    }
    let said = stmt.words.get(at..)?;
    (led && said.len() >= 2).then(|| (who, said.to_vec()))
}

const TALLY: Table = &[
    (
        "true|truthful|correct|accurate|truth|honest|telling the truth|tells the truth|told the truth|tell the truth",
        "T",
    ),
    (
        "false|untrue|incorrect|lie|lies|lying|lied|a lie|wrong|inaccurate",
        "F",
    ),
    ("other|others|rest|remaining|remainder", "rest"),
    ("all|every", "all"),
    ("none|no", "0"),
    ("exactly|precisely|only|just|single|a single", "="),
    ("at least|no fewer than|no less than", ">="),
    ("at most|no more than", "<="),
    (
        "statement|statements|claim|claims|answer|answers|remark|remarks|assertion|assertions|sentence|sentences|account|accounts|speaker|speakers|them|people|person|reply|replies",
        "st",
    ),
    ("and|while|whereas|but", "&"),
    (
        "of|the|these|those|is|are|was|were|it|a|an|that|in|fact|made|by|turns|out|being|been|has|have|had|there|among|above|their|they|what|said|says|each|makes|make",
        "",
    ),
    ("or", "or"),
    ("not|never", "not"),
];

// What a suspect says about who did it.
const DEED: Table = &[
    ("i|me|myself", "me"),
    ("not|never|innocent|blameless", "not"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or|or else", "or"),
    ("either", "either"),
    ("and", "&"),
    ("one of|one out of|among", "oneof"),
    ("none of", "noneof"),
    (
        "i think|i believe|i say|i know|i reckon|i am sure|i am certain",
        "",
    ),
    ("not only|not just|not merely", "!"),
    (
        "it|them|was|is|did|do|does|done|the|a|an|who|that|this|am|person|culprit|guilty|responsible|to blame|at fault|were|are|has|have|had|must|been|definitely|certainly|surely|one|guilty party|guilty one|thief|offender",
        "",
    ),
];

static TALLIES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[TALLY]));
static DEEDS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[DEED]));
static ASKS: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::REQUEST, &TALLY[..2], &[("single|one", "1")]]));

// Words around a count of true statements that add nothing to it.
const COUNTING: &str =
    "since from inquiry investigation further later afterwards out turned came comes happens \
    happen emerged emerges established found known know i learned learnt discovered inspector \
    detective judge police as now also we you us one here everyone knows afterward be to all told \
    speaking spoke telling told tells";

// How many statements are true, from "five of the six are false and just one is true".
fn tally(line: &str, n: usize) -> Option<usize> {
    // "True statements: exactly 1".
    if let Some(caps) = re!(r"^(T|F) st :? ?(?:= )?(\d)$").captures(line) {
        let k = text::count(group(&caps, 2)).filter(|k| *k <= n)?;
        return Some(if group(&caps, 1) == "T" { k } else { n - k });
    }
    let mut pending: Vec<&str> = Vec::new();
    let mut found: Option<usize> = None;
    let mut last = None;
    for token in line.split(' ').filter(|t| !t.is_empty()) {
        match token {
            "=" | "st" | "&" | "," | ":" | "-" | "(" | ")" => {}
            "T" | "F" => {
                let number = |t: &str| t.parse::<usize>().ok().filter(|k| *k <= n);
                let k = match pending.as_slice() {
                    ["all"] => n,
                    ["all", total] if number(total) == Some(n) => n,
                    ["rest"] => n.checked_sub(last?)?,
                    ["rest", k] => number(k).filter(|k| last.is_none_or(|l| l + k == n))?,
                    [k] => number(k)?,
                    [k, total] if number(total) == Some(n) => number(k)?,
                    // "Of these six sentences only one is true."
                    [total, k] if number(total) == Some(n) => number(k)?,
                    _ => return None,
                };
                let truths = if token == "T" { k } else { n - k };
                if found.is_some_and(|before| before != truths) {
                    return None;
                }
                (found, last) = (Some(truths), Some(k));
                pending.clear();
            }
            _ if token == "rest" || token == "all" || token.parse::<usize>().is_ok() => {
                pending.push(token);
            }
            _ => return None,
        }
    }
    found.filter(|_| pending.is_empty())
}

// "It was A or B", "A did not do it", "neither A nor B": who is named and
// whether the claim is that one of them did it.
fn deed(said: &str, me: usize) -> Option<Claim> {
    let mut people: Vec<usize> = Vec::new();
    let (mut nots, mut nors, mut ors, mut ands) = (0, 0, 0, 0);
    let (mut neither, mut oneof, mut noneof) = (false, false, false);
    let mut first_not = false;
    // How the last two names were joined, and whether the list was closed by a word.
    let (mut comma, mut closed) = (false, false);
    let mut joined = true;
    for (at, token) in said.split(' ').filter(|t| !t.is_empty()).enumerate() {
        let who = match token {
            "me" => Some(me),
            _ => token.strip_prefix('@').and_then(text::digit),
        };
        if let Some(who) = who {
            // Two people side by side with nothing to join them is not a list.
            // "Neither A nor B, C" does not say what C has to do with it.
            if !joined || people.contains(&who) || comma && closed {
                return None;
            }
            people.push(who);
            joined = false;
            continue;
        }
        comma = token == ",";
        closed |= !people.is_empty() && ["or", "nor", "&"].contains(&token);
        match token {
            "not" => {
                nots += 1;
                first_not |= at == 0;
            }
            "nor" => nors += 1,
            "or" => ors += 1,
            "&" => ands += 1,
            "," | "either" => {}
            "neither" => neither = true,
            "oneof" => oneof = true,
            "noneof" => noneof = true,
            _ => return None,
        }
        joined = true;
    }
    let many = people.len() > 1;
    let did = match (neither, noneof, nots) {
        (true, false, 0) if nors >= 1 && ands == 0 && ors == 0 && !oneof => false,
        (false, true, 0) if nors == 0 && !oneof => false,
        (false, false, 0) if nors == 0 => {
            let listed = if oneof {
                ors == 0 || ands == 0
            } else {
                ands == 0 && (ors >= 1 || !many)
            };
            if !listed {
                return None;
            }
            true
        }
        // "Not A, B" may go on to accuse B; "not A or B" clears both.
        (false, false, 1) if !many || (first_not && (ands == 0 && ors >= 1 || oneof)) => false,
        (false, false, k) if k >= 2 && k == people.len() && ors == 0 && nors == 0 => false,
        _ => return None,
    };
    if people.is_empty() {
        return None;
    }
    let any = Claim::Any(people.into_iter().map(Claim::Did).collect());
    Some(any.when(!did))
}

/// One culprit: every person makes one statement, a stated number of
/// the statements are true, and exactly one person fits.
pub(super) fn culprit(stmts: &[Stmt], names: &[String]) -> Option<String> {
    let n = names.len();
    if !(3..=9).contains(&n) {
        return None;
    }
    let mut talk = Vec::new();
    let mut rest = Vec::new();
    for stmt in stmts {
        match speech(stmt, names) {
            Some(said) => talk.push(said),
            None if stmt.quote.is_some() => return None,
            None => rest.push(stmt),
        }
    }
    let once = (0..n).all(|p| talk.iter().filter(|(who, _)| *who == p).count() == 1);
    if talk.len() != n || !once {
        return None;
    }
    let reader = |lexicon, extra| Reader {
        people: names,
        values: &[],
        extra,
        lexicon,
    };
    let group: Vec<String> = stmts
        .iter()
        .filter(|stmt| stmt.early)
        .flat_map(|stmt| gist::group_nouns(std::slice::from_ref(stmt), n, &TALLIES))
        .collect();
    let mut truths = None;
    let mut asks: Vec<&Stmt> = Vec::new();
    let mut single = false;
    let setting = gist::Scene {
        n,
        allowed: &["st", "all", "rest"],
        numbers: &[0],
        story: true,
        deed: true,
    };
    for stmt in rest {
        let read = gist::read(&reader(&TALLIES, &[]), &stmt.words)?;
        let counted = gist::has(&read.line, "T") || gist::has(&read.line, "F");
        // "One of the four boys is honest" counts people; the four vases do not speak.
        let fine = read.unread.iter().all(|w| {
            among(COUNTING, w)
                || gist::has(&read.line, "st") && !gist::risky(w) && gist::told(stmts, stmt, w)
                || group.iter().any(|noun| text::same_noun(noun, w))
        });
        let truths_word = |w: &str| {
            let mark = reader(&TALLIES, &[]).read(&[w.to_string()]);
            mark == "T" || mark == "F"
        };
        if counted && !stmt.ask && vet::partitive(&stmt.words, &truths_word) {
            return None;
        }
        let told = tally(&read.line, n).filter(|_| counted && fine && !stmt.ask);
        if let Some(k) = told {
            if truths.replace(k).is_some_and(|before| before != k) {
                return None;
            }
        } else if gist::requests(stmt) {
            asks.push(stmt);
        } else if counted {
            return None;
        } else {
            setting.admits(&reader(&TALLIES, &[]), stmts, stmt, false)?;
            // "Exactly one of six", "one, and only one, of them", "someone".
            single |= gist::has(&read.line, "1")
                || stmt
                    .words
                    .iter()
                    .any(|w| among("someone somebody", &w.to_ascii_lowercase()));
        }
    }
    let truths = truths?;
    // The words of the question ("who left the gate open") say nothing in a claim.
    let told: Vec<(String, String)> = asks
        .iter()
        .flat_map(|stmt| &stmt.words)
        .map(|word| word.to_ascii_lowercase())
        .filter(|word| word.bytes().all(|b| b.is_ascii_lowercase()))
        .filter(|word| {
            !among(
                "only just alone simply name names word words back other",
                word,
            )
        })
        .filter(|word| {
            !DEEDS.knows(word)
                && (!gist::hard(word) || among("removed switched swapped changed", word))
                && !gist::denies(word)
                && text::count(word).is_none()
        })
        .flat_map(|word| text::forms(&word))
        .map(|form| (form, String::new()))
        .collect();
    let mut claims = Vec::new();
    for (who, said) in &talk {
        let mut parts = Vec::new();
        for part in vet::clauses(said)? {
            let line = gist::whole(&reader(&DEEDS, &told), &part)?;
            parts.push(deed(&line, *who)?);
        }
        claims.push((*who, Claim::All(parts)));
    }
    let request = gist::request(&reader(&ASKS, &[]), stmts, &asks)?;
    let numbers = request.split(' ').filter_map(|t| t.parse::<usize>().ok());
    if gist::form(&request)? != Form::Name
        || !single
        || numbers.into_iter().any(|k| k != 1 && k != n)
    {
        return None;
    }
    let fits = |culprit: usize| {
        claims
            .iter()
            .filter(|(_, claim)| claim.holds(0, culprit, false))
            .count()
            == truths
    };
    let mut guilty = (0..n).filter(|c| fits(*c));
    let culprit = guilty.next().filter(|_| guilty.next().is_none())?;
    // "Who told the truth?" asks for a speaker, not for the culprit.
    let honest = |who: usize| {
        claims
            .iter()
            .find(|(speaker, _)| *speaker == who)
            .is_some_and(|(_, claim)| claim.holds(0, culprit, false))
    };
    let chosen = match (gist::has(&request, "T"), gist::has(&request, "F")) {
        (false, false) => culprit,
        (true, false) if truths == 1 => (0..n).find(|who| honest(*who))?,
        (false, true) if truths + 1 == n => (0..n).find(|who| !honest(*who))?,
        _ => return None,
    };
    names.get(chosen).cloned()
}

// Whether an unread word next to a count of a kind adds nothing to it: it
// leads up to the count, or only says where the whole group is. "Two knaves
// are bakers" and "two knaves in the bakery" do not count all the knaves.
fn idle(lower: &[String], word: &str) -> bool {
    const WHERE: &str = "island isle islet group room village town city party gathering circle \
        company bunch lot crowd club camp land country place";
    let placed = || {
        lower.iter().position(|w| w == word).is_some_and(|at| {
            let mut before = lower.iter().take(at).rev();
            let link = before.find(|w| !among("the this that our", w));
            let last = at + 1 == lower.len() && among(WHERE, word);
            last && link.is_some_and(|w| among("on in at here", w))
        })
    };
    among(COUNTING, word) || among(gist::CLOSED, word) || among(gist::FRAME, word) || placed()
}

// What one person says about the kinds of the others.
const KIND: Table = &[
    ("i|me|myself", "me"),
    (
        "truthful|honest|truth-teller|truth-tellers|truthteller|truthtellers|tells the truth|telling the truth|tell the truth|told the truth|speaks the truth|speaking the truth|trustworthy",
        "T",
    ),
    ("liar|liars|lying|lies|lie|lied|dishonest|untruthful", "F"),
    ("same|alike|identical|matching|match", "same"),
    ("different|differ|differs|unlike|differing|opposite", "diff"),
    ("both", "both"),
    (
        "all|everyone|everybody|all of us|every one of us|each of us|all of them|everyone here",
        "all",
    ),
    ("none of|none|no one|nobody|no", "none"),
    ("two kinds|two types|two sorts|two groups|two clans|two tribes|two camps|two classes|both kinds", ""),
    ("us|we|our group", "us"),
    ("more", "more"),
    ("fewer|less", "fewer"),
    ("than", "than"),
    ("exactly|precisely|just|only", "="),
    ("at least|no fewer than|no less than", ">="),
    ("at most|no more than", "<="),
    ("not|never", "not"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or", "or"),
    ("either", "either"),
    ("and|but|while|whereas", "&"),
    (
        "is|are|am|was|were|a|an|the|of|kind|kinds|type|types|sort|sorts|as|each other|one another|there|among|amongst|person|people|ones|in|total|altogether|always|group|here|present|that|who|be|being|to|with|category|nature|them|these",
        "",
    ),
];

static KINDS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[KIND]));
static WHICH: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::REQUEST, &KIND[1..3], &[("us|we", "us")]]));

// Words that say what a kind's statements are like.
const TRUE: &str = "true truth truthfully truly honestly truthful honest correct";
const FALSE: &str = "false falsehood falsehoods lies untruths lie lies lying lied falsely untrue untruth untruthful dishonest";

// The other words of a definition.
const DEFINING: &str = "every each all any whatever everything anything nothing something only ever always \
    never consistently invariably says say said saying it 's makes make made making tells tell telling told \
    utters utter speaks speak speaking statement statements remark remarks claim claims thing things \
    word words answer answers who whose which that he she they his her their its by meaning means \
    given whenever asked secretly known some while others someone person people member members \
    them two both live lives here there belong belongs belonging divided \
    split into exists exist has have been built can will not exactly";

// How often a kind keeps to its habit; anything short of always spoils it.
const HEDGES: &str =
    "mostly mainly largely usually generally normally typically often frequently sometimes \
    occasionally rarely seldom nearly almost partly half hardly barely commonly chiefly";

// Whether a description of the kinds leaves room for more than two sure
// ones: "a knight, a knave or a spy", "true or false statements".
fn loose(lower: &[String]) -> bool {
    const WHOLLY: &str =
        "every all any each everything anything whatever everyone everybody anyone anybody this \
        response reply answer whoever";
    let said = lower.join(" ");
    // "True statements about themselves", "lies in the morning".
    let bounded = re!(
        r"\b(?:true|truth|truthfully|lies?|lying|false|falsehoods?|untruths?)(?: (?:statements?|things?|remarks?|claims?|answers?|sentences?))? (?:to|about|in|on|during|when|by|with|after|before|at|for|until|while|except) (?:the )?([a-z']+)"
    )
    .captures_iter(&said)
    .filter_map(|caps| caps.get(1))
    .any(|m| !among(WHOLLY, m.as_str()));
    bounded
        || lower.iter().any(|w| among(HEDGES, w))
        || lower.iter().filter(|w| *w == "or").count() > 1
        || re!(
            r"\b(?:true|truths?) (?:or|and) (?:false|lies|falsehoods)\b|\bfalse (?:or|and) true\b",
            r"|, (?:an? |the )?[a-z-]+ (?:, )?or (?:an? |the )?[a-z-]+",
            r"|\b(?:do|does|say|says|tell|tells|make|makes) (?:both|either)\b"
        )
        .is_match(&said)
}

// Whether a kind word is defined as truthful: the clause that holds it
// says "true" or "false", turned round by a denial.
fn defined(kind: &str, rest: &[&Stmt]) -> Option<bool> {
    let mut found = None;
    for stmt in rest {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        let breaks = ["or", "and", "while", "whereas", "but", ";"];
        for clause in lower.split(|word| breaks.contains(&word.as_str())) {
            if !clause.iter().any(|word| text::same_noun(word, kind)) {
                continue;
            }
            let count = |list: &'static str| clause.iter().filter(|w| among(list, w)).count();
            let denials = clause
                .iter()
                .filter(|w| ["not", "never", "no"].contains(&w.as_str()))
                .count();
            let honest = match (count(TRUE), count(FALSE)) {
                (0, 0) => continue,
                (1.., 0) => denials % 2 == 0,
                (0, 1..) => denials % 2 == 1,
                _ => return None,
            };
            if found.is_some_and(|before| before != honest) {
                return None;
            }
            found = Some(honest);
        }
    }
    found
}

fn kind_of(person: usize, honest: bool) -> Claim {
    Claim::Kind(person, honest)
}

// One claim about kinds, with "me" already replaced by the speaker.
fn kind_atom(said: &str, n: usize) -> Option<Claim> {
    let person = |caps: &regex::Captures, at: usize| text::digit(group(caps, at));
    let honest = |caps: &regex::Captures, at: usize| group(caps, at) == "T";
    let everybody: Vec<usize> = (0..n).collect();
    // "Of the six of us", "of us five", "two of the five": the size of
    // the group said in passing is the second number of a claim.
    let mut tokens: Vec<&str> = said.split(' ').filter(|t| !t.is_empty()).collect();
    let numbers: Vec<usize> = (0..tokens.len())
        .filter(|at| tokens.get(*at).is_some_and(|t| t.parse::<usize>().is_ok()))
        .collect();
    if let [first, second] = numbers.as_slice() {
        let is_n = |at: &usize| tokens.get(*at).and_then(|t| text::count(t)) == Some(n);
        let by_us = |at: &usize| {
            tokens.get(at + 1) == Some(&"us")
                || at.checked_sub(1).and_then(|i| tokens.get(i)) == Some(&"us")
        };
        let size = match (is_n(first), is_n(second)) {
            (true, true) if by_us(first) && !by_us(second) => *first,
            (_, true) => *second,
            (true, false) => *first,
            _ => return None,
        };
        tokens.remove(size);
    }
    tokens.retain(|t| *t != "us");
    let said = tokens.join(" ");
    let said = said.trim_matches([' ', ',']);
    let list = |text: &str| -> Option<Vec<usize>> {
        let people: Option<Vec<usize>> = text
            .split(' ')
            .filter_map(|t| t.strip_prefix('@'))
            .map(text::digit)
            .collect();
        people.filter(|list| text::distinct(list) && !list.is_empty())
    };
    let range = |how: &str, k: usize, size: usize| match how {
        ">= " => (k, size),
        "<= " => (0, k),
        _ => (k, k),
    };
    if let Some(caps) = re!(r"^@(\d) (not )?(T|F)$").captures(said) {
        return Some(kind_of(
            person(&caps, 1)?,
            honest(&caps, 3) != caps.get(2).is_some(),
        ));
    }
    if let Some(caps) =
        re!(r"^(?:both )?(@\d(?: (?:, |& |, & )@\d)+) (not )?(both |all )?(not )?(T|F)$")
            .captures(said)
    {
        let people = list(group(&caps, 1))?;
        let honest = honest(&caps, 5);
        let each = |flip: bool| people.iter().map(|p| kind_of(*p, honest != flip)).collect();
        return match (
            caps.get(2).is_some(),
            caps.get(3).is_some(),
            caps.get(4).is_some(),
        ) {
            (false, _, false) => Some(Claim::All(each(false))),
            // "Are not both liars" denies the pair; "are both not liars" each one.
            (true, true, false) => Some(Claim::All(each(false)).when(true)),
            (false, true, true) => Some(Claim::All(each(true))),
            _ => None,
        };
    }
    if let Some(caps) = re!(r"^neither (@\d(?: (?:, |nor |, nor )@\d)+) (T|F)$").captures(said) {
        let people = list(group(&caps, 1))?;
        let honest = honest(&caps, 2);
        return Some(Claim::All(
            people.iter().map(|p| kind_of(*p, !honest)).collect(),
        ));
    }
    if let Some(caps) = re!(r"^(?:either )?(@\d(?: (?:, |or |, or )@\d)+) (T|F)$").captures(said) {
        let people = list(group(&caps, 1))?;
        let honest = honest(&caps, 2);
        return Some(Claim::Or(
            people.iter().map(|p| kind_of(*p, honest)).collect(),
        ));
    }
    // "At least one of A and B is a liar": a count within a few people.
    if let Some(caps) =
        re!(r"^(>= |<= |= )?(\d) (@\d(?: (?:, |& |, & |or |, or )@\d)+) (T|F)$").captures(said)
    {
        let people = list(group(&caps, 3))?;
        let k = text::count(group(&caps, 2)).filter(|k| *k <= people.len())?;
        let (lo, hi) = range(group(&caps, 1), k, people.len());
        let size = people.len();
        return Some(if honest(&caps, 4) {
            Claim::Count(people, lo, hi)
        } else {
            Claim::Count(people, size - hi, size - lo)
        });
    }
    if let Some(caps) = re!(r"^@(\d) (?:& |, & |, )@(\d) (not )?(same|diff)$")
        .captures(said)
        .or_else(|| re!(r"^@(\d) (not )?(same|diff) @(\d)$").captures(said))
    {
        // The two wordings hold the second person in different places.
        let digits: Vec<usize> = caps
            .iter()
            .skip(1)
            .flatten()
            .filter_map(|m| text::digit(m.as_str()))
            .collect();
        let [a, b] = digits.as_slice() else {
            return None;
        };
        let differ = gist::has(said, "diff") != gist::has(said, "not");
        // Of two people, exactly one truthful is the only way to differ.
        let one = Claim::Count(vec![*a, *b], 1, 1);
        return (a != b).then(|| one.when(!differ));
    }
    if let Some(caps) = re!(r"^(>= |<= |= )?(\d) (T|F)$").captures(said) {
        let k = text::count(group(&caps, 2)).filter(|k| *k <= n)?;
        let (lo, hi) = range(group(&caps, 1), k, n);
        return Some(if honest(&caps, 3) {
            Claim::Count(everybody, lo, hi)
        } else {
            Claim::Count(everybody, n - hi, n - lo)
        });
    }
    if let Some(caps) = re!(r"^(all|none) (T|F)$").captures(said) {
        let every = (group(&caps, 1) == "all") == honest(&caps, 2);
        let k = if every { n } else { 0 };
        return Some(Claim::Count(everybody, k, k));
    }
    if let Some(caps) = re!(r"^(more|fewer) (T|F) than (T|F)$").captures(said) {
        if group(&caps, 2) == group(&caps, 3) {
            return None;
        }
        // More truthful than lying: over half are truthful.
        let more_honest = (group(&caps, 1) == "more") == honest(&caps, 2);
        return Some(if more_honest {
            Claim::Count(everybody, n / 2 + 1, n)
        } else {
            Claim::Count(everybody, 0, (n - 1) / 2)
        });
    }
    None
}

/// Truth-tellers and liars: the kinds are learnt from how the prompt
/// defines them, every statement is read, and exactly one way of
/// sorting the people may fit under either reading of a spoken "or".
pub(super) fn kinds(stmts: &[Stmt], names: &[String]) -> Option<String> {
    let n = names.len();
    if !(2..=9).contains(&n) {
        return None;
    }
    let mut talk = Vec::new();
    let mut rest = Vec::new();
    for stmt in stmts {
        match speech(stmt, names) {
            Some(said) => talk.push(said),
            None if stmt.quote.is_some() => return None,
            None => rest.push(stmt),
        }
    }
    if talk.len() < 2 {
        return None;
    }
    let plain = Reader {
        people: names,
        values: &[],
        extra: &[],
        lexicon: &KINDS,
    };
    // The nouns for the group ("six guards", "every robot") say nothing in a claim.
    let mut nouns: Vec<String> = Vec::new();
    for stmt in &rest {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        for pair in lower.windows(2) {
            if let [lead, noun] = pair {
                let counts =
                    text::count(lead) == Some(n) || ["each", "every"].contains(&lead.as_str());
                if counts && noun.bytes().all(|b| b.is_ascii_lowercase()) && !KINDS.knows(noun) {
                    nouns.push(noun.clone());
                }
            }
        }
    }
    // Every other word of a claim that has no reading must be a kind.
    let mut extra: Vec<(String, String)> = Vec::new();
    let mut polarity: Vec<bool> = Vec::new();
    for (_, said) in &talk {
        let unread = gist::read(&plain, said)?.unread;
        for word in unread {
            if extra.iter().any(|(known, _)| *known == word)
                || nouns.iter().any(|noun| text::same_noun(noun, &word))
            {
                continue;
            }
            if let Some(honest) = defined(&word, &rest) {
                let symbol = if honest { "T" } else { "F" };
                for form in text::singulars(&word) {
                    extra.push((form.clone(), symbol.to_string()));
                    extra.push((format!("{form}s"), symbol.to_string()));
                }
                extra.push((word, symbol.to_string()));
                polarity.push(honest);
            }
        }
    }
    extra.extend(nouns.iter().flat_map(|noun| {
        text::singulars(noun)
            .into_iter()
            .flat_map(|form| [format!("{form}s"), form])
            .map(|form| (form, String::new()))
    }));
    let reader = |lexicon| Reader {
        people: names,
        values: &[],
        extra: &extra,
        lexicon,
    };
    // The words this prompt has for its two kinds.
    let named = |w: &str| {
        extra
            .iter()
            .any(|(known, symbol)| known == w && !symbol.is_empty())
    };
    let mut asks: Vec<&Stmt> = Vec::new();
    let mut facts: Vec<Claim> = Vec::new();
    let setting = gist::Scene {
        n,
        allowed: &["us", "all", "me"],
        numbers: &[],
        story: true,
        deed: false,
    };
    for stmt in &rest {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        if stmt.chat {
            continue;
        }
        let telling = lower.iter().any(|w| among(TRUE, w) || among(FALSE, w));
        if gist::requests(stmt) {
            asks.push(stmt);
            continue;
        }
        let read = gist::read(&reader(&KINDS), &stmt.words)?;
        let people = read.line.split(' ').filter(|t| t.starts_with('@')).count();
        let kinded = gist::has(&read.line, "T") || gist::has(&read.line, "F");
        // "Truth or lies!" is a title.
        let both = [TRUE, FALSE]
            .iter()
            .all(|list| lower.iter().any(|w| among(list, w)));
        if both && stmt.opens && lower.len() <= 5 && !gist::has(&read.line, "not") {
            continue;
        }
        // "All of them lied" is a fact about these people, not a definition.
        let told_fact =
            read.unread.is_empty() && kind_atom(read.line.trim_matches([' ', ',']), n).is_some();
        if (telling || kinded) && loose(&lower) {
            return None;
        }
        if telling && !told_fact {
            // "All three speak truly" is said of these people and defines nothing.
            let kinded = kinded || lower.iter().any(|w| named(w));
            if !kinded && vet::verdict(&stmt.words, names) {
                return None;
            }
            // A definition: its denials are read above; nothing else in
            // it may be a word that changes the puzzle, a third kind
            // would need a second "or", and a number in it must be the
            // size of the group or part of a stock phrase.
            let exempt = |w: &String| {
                among(TRUE, w)
                    || among(FALSE, w)
                    || KINDS.knows(w)
                    || extra.iter().any(|(k, _)| k == w)
            };
            let ors = lower.iter().filter(|w| *w == "or").count();
            let stock = |at: usize, k: usize| {
                let before = at
                    .checked_sub(1)
                    .and_then(|i| lower.get(i))
                    .map_or("", String::as_str);
                let after = lower.get(at + 1).map_or("", String::as_str);
                k == n
                    || (k == 1
                        && (["each", "every", "any"].contains(&before)
                            || among(
                                "statement remark claim thing sentence type kind sort",
                                after,
                            )))
                    || (k == 2
                        && among(
                            "kinds types sorts groups tribes clans categories classes",
                            after,
                        ))
            };
            let numbers = lower
                .iter()
                .enumerate()
                .filter_map(|(at, w)| text::count(w).map(|k| (at, k)));
            // "This sentence is false" and "whoever is guilty lies" define no kind.
            let defining = |w: &String| {
                if gist::superlative(w) {
                    return false;
                }
                exempt(w)
                    || nouns.iter().any(|noun| text::same_noun(noun, w))
                    || both && !gist::risky(w) && !among("clue clues fact facts sentence hint", w)
                    || among(DEFINING, w)
                    || text::count(w).is_some()
                    || !w.bytes().any(|b| b.is_ascii_alphanumeric())
                    || names.iter().any(|name| name.eq_ignore_ascii_case(w))
                    || !gist::risky(w) && gist::told(stmts, stmt, w)
            };
            if !lower.iter().all(defining)
                || lower.iter().any(|w| gist::hard(w) && !exempt(w))
                || ors > 1
                || numbers.into_iter().any(|(at, k)| !stock(at, k))
                || (people != 0 && people != n)
            {
                return None;
            }
        } else if kinded {
            // "Exactly two of them are knaves" is a fact about the group;
            // "each is a knight or a knave" only names the kinds again.
            // "Two of the knaves are bakers" does not say how many knaves there are.
            let kind =
                |w: &str| named(w) || ["T", "F"].contains(&plain.read(&[w.to_string()]).as_str());
            let sure = read.unread.len() <= 6
                && !read.unread.iter().any(|w| gist::risky(w))
                && !vet::partitive(&stmt.words, &kind);
            let line = read.line.trim_matches([' ', ',']);
            match kind_atom(line, n).filter(|_| sure) {
                Some(fact @ Claim::Count(..)) if read.unread.iter().all(|w| idle(&lower, w)) => {
                    facts.push(fact);
                }
                Some(_) => return None,
                None => {
                    // "Each of five islanders, A, B, ..., is a knight or a knave."
                    let choice = gist::has(line, "or") && people == n;
                    let names_kinds = line.split(' ').all(|t| {
                        choice && (t.starts_with('@') || text::count(t) == Some(n))
                            || [
                                "T", "F", "or", "either", "&", ",", "us", "all", "(", ")", ":", "-",
                            ]
                            .contains(&t)
                    });
                    // "All three are knaves" names one kind and offers no choice.
                    let sides =
                        gist::has(line, "or") || gist::has(line, "T") && gist::has(line, "F");
                    if !(sure && names_kinds && sides) {
                        return None;
                    }
                }
            }
        } else if vet::verdict(&stmt.words, names) {
            return None;
        } else {
            setting.admits(&reader(&KINDS), stmts, stmt, false)?;
        }
    }
    // A kind learnt from a definition needs both halves of it: what
    // the truthful do and what the others do.
    // Told of both kinds, one must be honest and the other not.
    let mut habits = (false, false);
    for stmt in rest.iter().filter(|stmt| !gist::requests(stmt)) {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        for clause in lower.split(|w| among("or and while whereas but ;", w)) {
            let spoken = |list: &'static str| clause.iter().any(|w| among(list, w));
            let turned = clause.iter().filter(|w| among("not never no", w)).count() % 2 == 1;
            match (spoken(TRUE), spoken(FALSE)) {
                (true, false) if !turned => habits.0 = true,
                (false, true) if turned => habits.0 = true,
                (true, false) | (false, true) => habits.1 = true,
                _ => {}
            }
        }
    }
    if habits.0 != habits.1 {
        return None;
    }
    let defines = |list: &'static str| {
        rest.iter()
            .flat_map(|stmt| &stmt.words)
            .any(|word| among(list, &word.to_ascii_lowercase()))
    };
    if !polarity.is_empty() && !(defines(TRUE) && defines(FALSE)) {
        return None;
    }
    let mut rules = Vec::new();
    for (who, said) in &talk {
        let line = gist::whole(&reader(&KINDS), said)?;
        let line = line
            .split(' ')
            .filter(|t| !["(", ")"].contains(t))
            .map(|t| {
                if t == "me" {
                    format!("@{who}")
                } else {
                    t.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        // "..., or both" settles which "or" is meant.
        let open = re!(r"(?: ,)? or both$");
        let both = open.is_match(&line);
        let line = open.replace(&line, "");
        let claim = joined(&line, &|said| kind_atom(said, n))?;
        let claim = match claim {
            Claim::Or(list) if both => Claim::Any(list),
            _ if both => return None,
            other => other,
        };
        rules.push((*who, claim));
    }
    let sorted = |strict: bool| {
        let fits = |bits: &u32| {
            rules
                .iter()
                .all(|(me, claim)| claim.holds(*bits, 0, strict) == (bits >> me & 1 == 1))
                && facts.iter().all(|fact| fact.holds(*bits, 0, strict))
        };
        (0..1u32 << n).filter(fits).take(2).collect::<Vec<u32>>()
    };
    // "Or" allows both, as a rule. Read as "one or the other but not
    // both" it must lead to the same answer, or to none at all, which
    // leaves only the first reading.
    let (open, strict) = (sorted(false), sorted(true));
    let [bits] = open.as_slice() else {
        return None;
    };
    let bits = *bits;
    if !strict.is_empty() && strict != open {
        return None;
    }
    let request = gist::request(&reader(&WHICH), stmts, &asks)?;
    let lying = match (gist::has(&request, "T"), gist::has(&request, "F")) {
        (true, false) => false,
        (false, true) => true,
        _ => return None,
    };
    let numbers = request.split(' ').filter_map(|t| t.parse::<usize>().ok());
    if numbers.into_iter().any(|k| k != n && k != 1) {
        return None;
    }
    let mut chosen: Vec<&str> = (0..n)
        .filter(|who| (bits >> who & 1 == 0) == lying)
        .filter_map(|who| names.get(who).map(String::as_str))
        .collect();
    match gist::form(&request)? {
        Form::Digits if gist::has(&request, "howmany") => Some(chosen.len().to_string()),
        Form::Array if gist::has(&request, "alpha") && !gist::has(&request, "keys") => {
            chosen.sort_unstable();
            text::json_array(&chosen)
        }
        _ => None,
    }
}
