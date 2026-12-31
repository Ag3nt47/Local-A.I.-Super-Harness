//! The second reading of seating round a circular table.

use super::gist::{self, Form, Stmt};
use super::text::{self, group, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Clue, Span, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    (
        "opposite|opposite to|across from|across the table from|diametrically opposite|facing|faces|straight across from|directly across from|across",
        "opp",
    ),
    (
        "next to|beside|adjacent to|right next door to|alongside|neighbour|neighbor|neighbours|neighbors|side by side|adjacent|neighbouring|neighboring|next door to|flanks|flank",
        "beside",
    ),
    ("left|left-hand", "lft"),
    ("right|right-hand", "rgt"),
    ("clockwise", "cw"),
    (
        "anticlockwise|anti-clockwise|counterclockwise|counter-clockwise",
        "acw",
    ),
    (
        "immediately|directly|just|straight|next|immediate|the very next|very next|right next to|right beside",
        "adj",
    ),
    ("right after|right before|right opposite|right across", "adj"),
    (
        "seat away|seats away|chair away|chairs away|place away|places away|spot away|spots away|position away|positions away|seat|seats|chair|chairs|place|places|spot|spots|position|positions|stool|stools|step|steps|space|spaces",
        "seat",
    ),
    (
        "person|people|friend|friends|guest|guests|diner|diners|player|players|member|members|others|delegate|delegates|colleague|colleagues",
        "ppl",
    ),
    (
        "between|in between|separating|separate|separates|separated|flanked by|sandwiched between",
        "btw",
    ),
    ("them|they|the two|the pair|those two|each other|one another", "them"),
    ("both", "both"),
    ("none of|none", "none"),
    ("not|never", "not"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or", "or"),
    ("either", "either"),
    ("and|but|while|whereas|and also", "&"),
    ("exactly|precisely", "="),
    (
        "circular|circle|ring|round table|round a table|around a table|round",
        "ring",
    ),
    ("inward", "inward"),
    (
        "after|sits|sit|is seated|are seated|is sitting|are sitting|sat|seated|sitting|is|are|was|were|does|do|did|in|at|of|from|to|on|table|around|has|have|had|as|takes|take|took|occupies|occupy|comes|come|placed|put|positioned|located|found|there|going|moving|proceeding|reading|working|heading|continuing|counting|then|so|the|a|an|with|also|too|that|this|it|evenly|equally|spaced|equal|intervals|all|each|every|everyone|everybody|side|hand|along|way|round the table|around the table|with one of them on each side|with one on each side|one of them on each side|one on each side|one on either side|him|apart|by|who|which|whose",
        "",
    ),
    ("one of", "oneof"),
];

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[gist::ASKER, WORDS]));
static ASKS: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::ASKER, gist::REQUEST, WORDS]));

type Carry = (usize, usize);

fn person(caps: &regex::Captures, at: usize) -> Option<usize> {
    text::digit(group(caps, at))
}

fn beside(a: usize, b: usize) -> Clue {
    Clue::Gap {
        a: Who::Person(a),
        b: Who::Person(b),
        lo: 1,
        hi: 1,
        span: Span::RoundApart,
    }
}

// `a` sits `steps` seats clockwise from `b`.
fn turn(a: usize, b: usize, steps: usize, n: usize) -> Option<Clue> {
    let steps = i32::try_from(steps % n).ok().filter(|s| *s > 0)?;
    Some(Clue::Gap {
        a: Who::Person(a),
        b: Who::Person(b),
        lo: steps,
        hi: steps,
        span: Span::Round,
    })
}

// `count` people sit between the two, one way round or the other.
fn apart(a: usize, b: usize, count: usize, n: usize) -> Option<Clue> {
    let gap = count + 1;
    let short = i32::try_from(gap.min(n.checked_sub(gap)?))
        .ok()
        .filter(|s| *s >= 1)?;
    Some(Clue::Gap {
        a: Who::Person(a),
        b: Who::Person(b),
        lo: short,
        hi: short,
        span: Span::RoundApart,
    })
}

struct Table8 {
    n: usize,
    /// Whether the prompt says everybody faces the middle, which fixes left and right.
    inward: bool,
}

impl Table8 {
    fn clause(&self, said: &str, carry: Option<Carry>) -> Option<(Clue, Option<Carry>)> {
        let n = self.n;
        let said = match carry {
            Some((subject, _)) if !said.starts_with('@') && !said.contains("them") => {
                let first = said.split(' ').next().unwrap_or("");
                let leads = [
                    "opp", "beside", "adj", "not", "neither", "cw", "acw", "lft", "rgt",
                ];
                let counted = first.parse::<usize>().is_ok() && !said.contains("btw");
                if leads.contains(&first) || counted {
                    format!("@{subject} {said}")
                } else {
                    said.to_string()
                }
            }
            _ => said.to_string(),
        };
        let said = said.as_str();
        let list = |text: &str| text::listed(text).filter(|l| !l.is_empty());
        if let Some(caps) = re!(r"^@(\d) (not )?(?:adj )?opp @(\d)$")
            .captures(said)
            .or_else(|| re!(r"^@(\d) (?:& |, )@(\d) (not )?(?:adj )?opp(?: them)?$").captures(said))
        {
            let people: Vec<usize> = caps
                .iter()
                .skip(1)
                .flatten()
                .filter_map(|m| text::digit(m.as_str()))
                .collect();
            let [a, b] = people.as_slice() else {
                return None;
            };
            if n % 2 == 1 || a == b {
                return None;
            }
            let clue = turn(*a, *b, n / 2, n)?;
            return Some((clue.when(gist::has(said, "not")), Some((*a, *b))));
        }
        // Neighbours: one person and a list, or a pair.
        if let Some(caps) = re!(
            r"^@(\d) (not )?(?:adj )?beside (both |either |neither )?(@\d(?: (?:, |& |, & |or |, or |nor |, nor )@\d)*)$"
        )
        .captures(said)
        {
            let me = person(&caps, 1)?;
            let others = list(group(&caps, 4))?;
            let denied = caps.get(2).is_some();
            let joins = |word: &str| group(&caps, 4).split(' ').any(|t| t == word);
            let neither = group(&caps, 3) == "neither ";
            // "Not next to B or C" and "next to neither B nor C" deny each;
            // "next to B and C" holds for each; other mixtures are unclear.
            let each_denied = match (denied, neither, others.len()) {
                (d, false, 1) => d,
                (true, false, _) if !joins("&") && !joins("nor") => true,
                (false, true, _) if !joins("&") && !joins("or") => true,
                (false, false, _) if !joins("or") && !joins("nor") => false,
                _ => return None,
            };
            if others.contains(&me) || others.len() > 2 && !each_denied {
                return None;
            }
            let all = others.iter().map(|o| beside(me, *o).when(each_denied)).collect();
            return Some((Clue::All(all), Some((me, *others.last()?))));
        }
        if let Some(caps) =
            re!(r"^@(\d) (?:& |, )@(\d) (not )?(?:adj )?beside(?: them)?$").captures(said)
        {
            let (a, b) = (person(&caps, 1)?, person(&caps, 2)?);
            return (a != b).then_some((beside(a, b).when(caps.get(3).is_some()), Some((a, b))));
        }
        if let Some(caps) = re!(
            r"^(?:neither|none) (@\d(?: (?:, |& |, & |nor |or |, nor )@\d)+) (?:adj )?beside @(\d)$"
        )
        .captures(said)
        {
            let other = person(&caps, 2)?;
            let all = list(group(&caps, 1))?
                .into_iter()
                .map(|p| beside(p, other).not())
                .collect();
            return Some((Clue::All(all), None));
        }
        if let Some(caps) = re!(r"^@(\d) (?:adj )?btw @(\d) & @(\d)$")
            .captures(said)
            .or_else(|| re!(r"^@(\d) 's beside @(\d) & @(\d)$").captures(said))
        {
            let (me, a, b) = (person(&caps, 1)?, person(&caps, 2)?, person(&caps, 3)?);
            let fine = me != a && me != b && a != b;
            return fine.then_some((Clue::All(vec![beside(me, a), beside(me, b)]), None));
        }
        // A stated number of seats one way round.
        if let Some(caps) =
            re!(r"^@(\d) (not )?(?:(adj)|(?:= )?(\d) seat) (?:adj )?(cw|acw|lft|rgt) @(\d)$")
                .captures(said)
        {
            let (me, other) = (person(&caps, 1)?, person(&caps, 6)?);
            let steps = match caps.get(4) {
                Some(count) => text::count(count.as_str()).filter(|k| (1..n).contains(k))?,
                None => 1,
            };
            let clockwise = match group(&caps, 5) {
                "cw" => true,
                "acw" => false,
                // Facing the middle, the seat on one's left is the next one clockwise.
                side if self.inward => side == "lft",
                _ => return None,
            };
            let steps = if clockwise { steps } else { n - steps };
            let clue = turn(me, other, steps, n)?;
            return Some((clue.when(caps.get(2).is_some()), Some((me, other))));
        }
        if let Some(caps) = re!(r"^@(\d) @(\d) 's (cw|acw) beside$").captures(said) {
            let (me, other) = (person(&caps, 1)?, person(&caps, 2)?);
            let steps = if group(&caps, 3) == "cw" { 1 } else { n - 1 };
            return Some((turn(me, other, steps, n)?, Some((me, other))));
        }
        if let Some(caps) = re!(r"^@(\d) 's (cw|acw) beside @(\d)$").captures(said) {
            let (me, other) = (person(&caps, 1)?, person(&caps, 3)?);
            let steps = if group(&caps, 2) == "cw" { 1 } else { n - 1 };
            return Some((turn(other, me, steps, n)?, Some((me, other))));
        }
        // How many sit between two people.
        let between = [
            re!(r"^(?:= )?(\d) (?:ppl |seat )?btw @(\d) (?:& )?@(\d)$"),
            re!(r"^btw @(\d) & @(\d) (?:= )?(\d)(?: ppl| seat)?$"),
            re!(r"^@(\d) & @(\d) btw (?:= )?(\d)(?: ppl| seat)?$"),
            re!(r"^@(\d) & @(\d) (?:= )?(\d) (?:ppl |seat )?btw(?: them)?$"),
        ];
        for (at, pattern) in between.iter().enumerate() {
            if let Some(caps) = pattern.captures(said) {
                let (count, a, b) = if at == 0 { (1, 2, 3) } else { (3, 1, 2) };
                let (a, b) = (person(&caps, a)?, person(&caps, b)?);
                let clue = apart(a, b, text::count(group(&caps, count))?, n)?;
                return (a != b).then_some((clue, Some((a, b))));
            }
        }
        if let Some(caps) = re!(r"^(?:= )?(\d) (?:ppl |seat )?btw them$").captures(said) {
            let (a, b) = carry?;
            return Some((apart(a, b, text::count(group(&caps, 1))?, n)?, carry));
        }
        None
    }
}

// Facing the middle and even spacing, said in one way.
fn plainly(words: &[String]) -> Vec<String> {
    let inward = re!(
        r"(?i)\b(?:look|looks|looked|looking|face|faces|faced|facing|turned|gazing)(?: (?:to|towards|toward|at|into|in))?(?: (?:the|its|their))?(?: table 's)? (?:centre|center|middle|inside|inwards|inward|in)\b(?: of (?:the|it)(?: (?:table|circle|ring))?)?"
    );
    let even = re!(
        r"(?i)\b(?:with|at) (?:the )?(?:same|equal|even|regular) (?:distances?|spacing|gaps?|intervals?|spaces?)(?: (?:between them|between (?:all )?(?:the |neighbouring |adjacent )?(?:chairs|seats|places)|between each other|apart|from each other|from one another))?"
    );
    let said = words.join(" ");
    // "Max sits between Bo and Cy, right next to both of them."
    let flanked = re!(
        r"^([A-Z][a-z]+) (?:is |was )?(?:sits|sat|sitting|seated)(?: directly| immediately| right)? between ([A-Z][a-z]+) and ([A-Z][a-z]+) ,? ?(?:right |directly |immediately )?(?:next to|beside|adjacent to) (?:both(?: of them)?|each(?: of them)?)$"
    );
    let said = flanked.replace(&said, "$1 is next to $2 and $1 is next to $3");
    let said = inward.replace_all(&said, "inward");
    even.replace_all(&said, "evenly spaced")
        .split(' ')
        .map(str::to_string)
        .collect()
}

// Whether a statement says that everybody faces the middle. The words that
// lead up to it, from the last comma on, may name only the whole group
// and the table: "some facing the centre" and "with their backs facing
// the centre" are other matters.
fn all_inward(reader: &Reader, words: &[String], n: usize) -> bool {
    let Some(at) = words.iter().position(|w| w == "inward") else {
        return false;
    };
    let from = words
        .iter()
        .take(at)
        .rposition(|w| [",", ";", ":", "(", ")", "-"].contains(&w.as_str()))
        .map_or(0, |i| i + 1);
    let lead = words.get(from..at).unwrap_or_default();
    let after = words.get(at + 1).map_or("", String::as_str);
    let part = lead
        .iter()
        .any(|w| text::among("one some who that which he she it", &w.to_ascii_lowercase()));
    let line = reader.read(lead);
    let whole = line
        .split(' ')
        .filter(|t| !t.is_empty())
        .all(|t| ["ppl", "seat", "ring", "them", "&"].contains(&t) || text::count(t) == Some(n));
    let ends = ["", ",", ";", ":", ")", "-", "and", "with"].contains(&after);
    whole && !part && ends && !words.iter().any(|w| w == "back" || w == "backs")
}

/// Who sits where round a table, listed one way round from a named person.
pub(super) fn ring(stmts: &[Stmt], names: &[String]) -> Option<String> {
    let n = names.len();
    if !(3..=8).contains(&n) || stmts.iter().any(|stmt| stmt.quote.is_some()) {
        return None;
    }
    let plain: Vec<Stmt> = stmts
        .iter()
        .map(|stmt| Stmt {
            words: vet::turned(&plainly(&stmt.words)),
            ..stmt.clone()
        })
        .collect();
    let stmts = plain.as_slice();
    let nouns = gist::noun_forms(&gist::group_nouns(stmts, n, &CLUES), "ppl");
    let reader = |lexicon| Reader {
        people: names,
        values: &[],
        extra: &nouns,
        lexicon,
    };
    // Whether everybody faces the middle is said in the setting, so it is looked for first.
    let inward = stmts
        .iter()
        .any(|stmt| all_inward(&reader(&CLUES), &stmt.words, n));
    let table = Table8 { n, inward };
    let read = |said: &str, carry: Option<Carry>| table.clause(said, carry);
    // Turning the whole table changes nothing, so the first person is pinned.
    let mut clues = vec![Clue::At(Who::Person(0), 1)];
    let mut asks: Vec<&Stmt> = Vec::new();
    let mut round = false;
    let setting = gist::Scene {
        n,
        allowed: &["ppl", "seat", "ring", "inward", "them", "oneof"],
        numbers: &[],
        story: false,
        deed: false,
    };
    for stmt in stmts {
        let line = gist::careful(&reader(&CLUES), &stmt.words)
            .filter(|line| line.contains('@') && !stmt.ask && !vet::sidelong(&stmt.words))
            .map(|line| {
                let line = vet::unpicked(&line);
                let line = re!(r"(@\d) 's(?: seat)?( |$)")
                    .replace_all(&line, "$1$2")
                    .into_owned();
                let line = gist::uncounted(&line.replace("= opp", "opp"), &["seat", "ppl"]);
                // "The first seat clockwise from B" is one seat along.
                let line = re!(r"\bo(\d)( seat)? (cw|acw)\b").replace_all(&line, "$1 seat $3");
                re!(r"(\d) ppl").replace_all(&line, "$1").into_owned()
            });
        let line = line.map(|line| gist::echoed(line.trim_matches([' ', ',', ':', '-'])));
        let clue = line
            .as_deref()
            .and_then(|line| text::compound(line, None, 4, &read));
        if let Some(clue) = clue {
            clues.push(clue);
        } else if gist::requests(stmt) {
            asks.push(stmt);
        } else {
            setting.admits(&reader(&CLUES), stmts, stmt, false)?;
            let line = gist::read(&reader(&CLUES), &stmt.words)?.line;
            round |= gist::has(&line, "ring");
        }
    }
    if clues.len() < 2 || !round {
        return None;
    }
    let request = gist::request(&reader(&ASKS), stmts, &asks)?;
    let tokens: Vec<&str> = request.split(' ').filter(|t| !t.is_empty()).collect();
    let mut people: Vec<usize> = tokens
        .iter()
        .filter_map(|t| t.strip_prefix('@').and_then(text::digit))
        .collect();
    people.dedup();
    let unfit = [
        "not", "neither", "opp", "beside", "btw", "keys", "alpha", "lft", "rgt", "none",
    ];
    let numbers = tokens.iter().filter_map(|t| t.parse::<usize>().ok());
    if unfit.iter().any(|t| tokens.contains(t)) || numbers.into_iter().any(|k| k != n && k != 1) {
        return None;
    }
    let [from] = people.as_slice() else {
        return None;
    };
    let clockwise = match (tokens.contains(&"cw"), tokens.contains(&"acw")) {
        (true, false) => true,
        (false, true) => false,
        _ => return None,
    };
    if gist::form(&request)? != Form::Array {
        return None;
    }
    let step = if clockwise { 1 } else { n - 1 };
    let order = world::decide(n, 1, &clues, |w| {
        (0..n)
            .map(|at| w.holder(0, (w.value(0, *from)? + at * step) % n))
            .collect::<Option<Vec<_>>>()
    })?;
    let listed: Option<Vec<&str>> = order
        .iter()
        .map(|p| names.get(*p).map(String::as_str))
        .collect();
    text::json_array(&listed?)
}
