//! Numbered places in a row, each with an owner and possibly an item,
//! from clues about sides, neighbours, ends and numbers. The row's own
//! noun becomes "slot" and its two directions "lo" and "hi", so the clue
//! patterns do not depend on what the row is or which way it runs.

use super::text::{self, group, Doc, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    ("left|left-hand", "d:left"),
    ("right|right-hand", "d:right"),
    ("west|western", "d:west"),
    ("east|eastern", "d:east"),
    ("north|northern", "d:north"),
    ("south|southern", "d:south"),
    ("front", "d:front"),
    ("back|rear", "d:back"),
    ("top", "d:top"),
    ("bottom", "d:bottom"),
    ("leftmost", "d:left end"),
    ("rightmost", "d:right end"),
    ("westernmost", "d:west end"),
    ("easternmost", "d:east end"),
    ("northernmost", "d:north end"),
    ("southernmost", "d:south end"),
    ("numbered|labelled|labeled", "numbered"),
    ("number|numbers", "num"),
    ("lower-numbered", "less"),
    ("higher-numbered", "more"),
    ("even-numbered|even", "even"),
    ("odd-numbered|odd", "odd"),
    (
        "immediately|directly|just|next|very next|the very next|immediate",
        "adj",
    ),
    ("next one|very next one|the very next one", "adj slot"),
    ("somewhere|anywhere|further|farther", "some"),
    ("far", "far"),
    (
        "next to|beside|adjacent to|alongside|neighbouring|neighboring|next door to|right next to|right beside|neighbour of|neighbor of|adjoins|adjoining|borders|bordering|abuts",
        "beside",
    ),
    ("each other|one another", "eo"),
    ("the one|is the one|that of", ""),
    ("going|running|counting|reading|moving|heading|as you go", ""),
    (
        "end|ends|one end|either end|an end|one of the ends|one of the two ends|one of the two end|one of the end|either of the two end|either of the end|outer|outermost|an outer|one of the outer|one of the two outer",
        "end",
    ),
    ("middle|centre|center|central", "mid"),
    ("higher|greater|larger|bigger", "more"),
    ("lower|smaller", "less"),
    (
        "between|in between|separate|separates|separating|separated",
        "btw",
    ),
    ("apart", "apart"),
    ("them", "them"),
    ("where", "where"),
    ("order|in order", "order"),
    (
        "starting from|starting with|starting at|beginning from|beginning with|beginning at|start from|start with|start at",
        "start",
    ),
    (
        "sum|add up to|adds up to|sum to|sums to|total|totals|make a total of",
        "sum",
    ),
    ("plus|added to", "plus"),
    ("lowest-numbered|lowest numbered", "o1"),
    ("highest-numbered|highest numbered", "last"),
    (
        "adjacent|side by side|neighbours|neighbors|next-door neighbours|next-door neighbors|next door neighbours|next door neighbors",
        "beside eo",
    ),
    ("sandwiched between", "btw"),
    ("whose", "who"),
    (
        "owner|owners|occupant|occupants|occupier|occupiers|holder|holders|resident|residents|tenant|tenants|user|users",
        "",
    ),
    ("differ by|differs by", "diffby"),
    ("last", "last"),
    ("descending|decreasing", "desc"),
    ("ascending|increasing|down to|up to|through|down|up", ""),
    ("each|every", "each"),
    ("different|distinct|unique", "diff"),
    ("%list", "list"),
    ("she|he|they|it|her|his|their|its", "it"),
    (
        "is|are|was|were|has|have|had|having|holds|hold|held|holding|contains|contain|containing|keeps|kept|stores|stored|storing|sells|sold|selling|runs|run|ran|running|owns|own|owned|uses|used|using|rents|rented|gets|got|sits|sit|stands|stand|lies|lie|located|found|placed|lives|live|living|works|work|working|belongs|belonging|assigned|given|in|at|on|of|to|from|by|with|that|there|does|do|did|than|to the|on the|side|row|line|as|equals|equal|comes|falls",
        "",
    ),
];

// The words that announce the numbering of the row.
const FRAMED: &str = "numbered labelled labeled";

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[text::TURN, WORDS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::REPLY, WORDS, text::BASE]));

/// A place given by who or what is there, or by its number from zero.
#[derive(Clone, Copy)]
pub(super) enum Spot {
    Of(Who),
    Fixed(usize),
}

pub(super) struct Row {
    pub(super) n: usize,
    pub(super) items: bool,
}

pub(super) fn solve(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &CLUES)?;
    let n = doc.people.len();
    if !(2..=8).contains(&n) || doc.body.iter().any(|line| line.quote.is_some()) {
        return None;
    }
    // The opening says what is numbered, lists who is there and may list
    // what the places hold. It ends with the last of those sentences.
    let lower = |line: &text::Line| -> Vec<String> {
        line.words.iter().map(|w| w.to_ascii_lowercase()).collect()
    };
    let numbered = doc
        .body
        .iter()
        .position(|line| lower(line).iter().any(|w| text::among(FRAMED, w)))?;
    let named = doc
        .body
        .iter()
        .position(|line| doc.people.iter().all(|person| line.words.contains(person)))?;
    let mut items: Option<Vec<String>> = None;
    let mut shapes: Vec<Vec<String>> = Vec::new();
    let mut opening = numbered.max(named) + 1;
    for (at, line) in doc.body.iter().enumerate() {
        let (shape, mut found) = text::lists(&line.words, n);
        if let Some(list) = found.pop() {
            if !found.is_empty() || items.replace(list.values).is_some() {
                return None;
            }
            opening = opening.max(at + 1);
        }
        shapes.push(shape);
    }
    // The row's noun: the last plural before "numbered" that the rest of
    // the prompt uses too.
    let all: Vec<String> = doc.body.iter().flat_map(lower).collect();
    let head = lower(doc.body.get(numbered)?);
    let before = head.iter().position(|w| text::among(FRAMED, w))?;
    let noun = head
        .get(..before)?
        .iter()
        .rev()
        .flat_map(|plural| {
            text::singulars(plural)
                .into_iter()
                .skip(1)
                .map(move |one| (one, plural))
        })
        .find(|(one, _)| all.iter().any(|w| w == one))?;
    let mut extra: Vec<(String, String)> = [noun.0.clone(), noun.1.clone()]
        .map(|form| (form, "slot".to_string()))
        .to_vec();
    let values = [Vec::new(), items.clone().unwrap_or_default()];
    let plain = Reader {
        people: &doc.people,
        values: &[],
        extra: &extra,
        lexicon: &CLUES,
    };
    let mut sides: Option<(String, String)> = None;
    let (mut listed, mut shared, mut counted) = (false, false, false);
    let mut story: Vec<String> = Vec::new();
    for shape in shapes.iter().take(opening) {
        // "The drum is in hut 5" is a clue wherever it stands.
        let held = |w: &String| {
            let mut all = items.iter().flatten();
            all.any(|item| text::same_noun(item, &w.to_ascii_lowercase()))
        };
        if shape.iter().any(held) || vet::lavish(shape, n) {
            return None;
        }
        let mut said = plain.read(shape);
        if !text::speaks(&said, &[]) {
            return None;
        }
        // "numbered 1 to 5 from left to right" gives the size and the sides.
        // "Numbered from 1 on the left to 5 on the right" says the same.
        let said_plain =
            re!(r"numbered 1 (d:[a-z]+) (\d) (d:[a-z]+)").replace(&said, "numbered 1 $2 $1 $3");
        said = said_plain.into_owned();
        let framed = said.contains("numbered");
        if let Some(caps) =
            re!(r"numbered 1 (?:- )?(\d)(?: (?:, )?(d:[a-z]+) (d:[a-z]+))?").captures(&said)
        {
            let fits = text::count(group(&caps, 1)) == Some(n) && !counted;
            if let (Some(lo), Some(hi)) = (caps.get(2), caps.get(3)) {
                sides = Some((lo.as_str().to_string(), hi.as_str().to_string()));
            }
            counted = true;
            let cut = caps.get(0)?.range();
            said.replace_range(cut, "");
            if !fits {
                return None;
            }
        }
        // Away from the numbering, "the front door" is only a door.
        if !framed {
            said = re!(r"d:[a-z]+ (\?[a-z-]+)")
                .replace_all(&said, "$1")
                .into_owned();
        }
        let allowed = [
            "slot", "1", "each", "diff", "list", "it", "num", "=", "them", "beside", "eo",
        ];
        let names = text::scene(&said, n, &allowed)?;
        if (names && listed) || (said.contains("list") && !said.contains("diff")) {
            return None;
        }
        listed |= names;
        shared |= names && said.split(' ').any(|t| ["each", "1", "diff"].contains(&t));
        story.extend(text::unknown(&said).map(str::to_string));
    }
    if !(listed && shared && counted) || sides.as_ref().is_some_and(|(lo, hi)| lo == hi) {
        return None;
    }
    // The opening's own words ("market", "sells") carry nothing later on.
    for word in &story {
        extra.extend(
            text::forms(word)
                .into_iter()
                .map(|form| (form, String::new())),
        );
    }
    let row = Row {
        n,
        items: items.is_some(),
    };
    let read = |lexicon: &Lexicon, words: &[String]| {
        let reader = Reader {
            people: &doc.people,
            values: &values,
            extra: &extra,
            lexicon,
        };
        // "A has an even-numbered locker, which holds neither" goes on
        // about A's place. After "A's is next to B's, which ..." it would
        // be B's, so that is left unread.
        let said = reader.read(words);
        let places = |part: &str| {
            part.split(' ')
                .filter(|t| t.starts_with(['@', '#']))
                .count()
        };
        let said = match said.split_once(" , which ") {
            Some((before, after)) if places(before) == 1 => format!("{before} , & it {after}"),
            _ => said,
        };
        refer(&said, sides.as_ref(), n)
    };
    let clause = |clause: &str, subject: Option<Who>| row.clause(clause, subject);
    let mut clues = Vec::new();
    for line in doc.body.iter().skip(opening) {
        if vet::sidelong(&line.words) {
            return None;
        }
        let said = read(&CLUES, &line.words);
        clues.push(text::compound(&said, None, 4, &clause)?);
    }
    if clues.is_empty() {
        return None;
    }
    let question = doc.question.as_ref().map(|q| read(&CLUES, q));
    let reply = read(&REPLIES, &doc.reply);
    let cats = if row.items { 2 } else { 1 };
    let name = |at: usize| doc.people.get(at).map(String::as_str);
    if text::name_only(&reply, &story) {
        let caps = re!(r"^who (#1\.\d|=\d)$").captures(question.as_deref()?)?;
        let spot = row.spot(group(&caps, 1), None)?;
        let who = world::decide(n, cats, &clues, |w| match spot {
            Spot::Of(who) => w.person(who),
            Spot::Fixed(at) => w.holder(0, at),
        })?;
        return name(who).map(str::to_string);
    }
    if text::digits_only(&reply) {
        let caps =
            re!(r"^which (?:slot )?(?:num )?(@\d|#1\.\d)$").captures(question.as_deref()?)?;
        let Spot::Of(who) = row.spot(group(&caps, 1), None)? else {
            return None;
        };
        let at = world::decide(n, cats, &clues, |w| w.value(0, w.person(who)?))?;
        return Some((at + 1).to_string());
    }
    // Everybody in the order of the row.
    // The question may only ask who is where; any direction it gives is
    // read together with the instruction.
    let asks = [
        "who", "which", "slot", "where", "each", "order", "it", "them", ",",
    ];
    // "Which one", "each one": not the number of a place.
    let question = question.map(|q| {
        re!(r"\b(which|each) 1\b")
            .replace_all(&q, "$1")
            .into_owned()
    });
    let (wide, ends): (Vec<&str>, Vec<&str>) = question
        .as_deref()
        .unwrap_or("who")
        .split(' ')
        .partition(|t| asks.contains(t));
    let fine = wide.iter().any(|t| ["who", "which"].contains(t));
    let (stated, order) = text::array_reply(&reply, &story)?;
    // Two ends make a range only with a word that joins them: "last
    // bay 1" is not "from the last bay to bay 1".
    let asked = doc.question.iter().flatten().chain(&doc.reply);
    let ranged = asked.map(|word| word.to_ascii_lowercase()).any(|word| {
        text::among("to through until ending ends finishing towards -", &word)
            || re!(r"^\d-\d$").is_match(&word)
    });
    // "Hut 5 first", "hut 1 first and hut 5 last".
    let first = re!(r"((?:slot |num )*=?\d) o1(?: (?:& |, )*((?:slot |num )*=?\d) last)?");
    let ranged = ranged
        || first
            .captures(&order)
            .is_some_and(|caps| caps.get(2).is_some());
    let order = first.replace(&order, "start $1 $2");
    let reversed = direction(&format!("{} {order}", ends.join(" ")), ranged, n, &story)?;
    if !fine || stated.is_some_and(|s| s != n) {
        return None;
    }
    let mut order = world::decide(n, cats, &clues, |w| {
        (0..n).map(|at| w.holder(0, at)).collect::<Option<Vec<_>>>()
    })?;
    if reversed {
        order.reverse();
    }
    text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
}

// "in stall order, from stall 1 to stall 5": whether the list runs down
// the numbers instead of up. Numbers and sides must agree.
fn direction(order: &str, ranged: bool, n: usize, nouns: &[String]) -> Option<bool> {
    let mut numbers = Vec::new();
    let mut sides = Vec::new();
    let (mut named, mut down, mut started) = (false, false, false);
    for token in order.split(' ').filter(|t| !t.is_empty()) {
        match token {
            "slot" | "num" | "order" => named = true,
            "start" if !started => started = true,
            "desc" if !down => down = true,
            "," | "-" | ":" | "(" | ")" | "'s" | "end" => {}
            // The only other words allowed name the group.
            _ if token
                .strip_prefix('?')
                .is_some_and(|word| text::member(word, nouns)) => {}
            "lo" | "hi" => sides.push(token == "lo"),
            _ => numbers.push(
                token
                    .strip_prefix('=')
                    .and_then(text::count)
                    .or(text::count(token))?,
            ),
        }
    }
    // Both ends are given, or only the one the list starts from.
    let by_number = match numbers.as_slice() {
        [] => None,
        [1, last] if *last == n && ranged => Some(false),
        [first, 1] if *first == n && ranged => Some(true),
        [1] if started => Some(false),
        [last] if started && *last == n => Some(true),
        _ => return None,
    };
    let by_side = match sides.as_slice() {
        [] => None,
        [true, false] if ranged => Some(false),
        [false, true] if ranged => Some(true),
        [from_low] if started => Some(!*from_low),
        _ => return None,
    };
    match (by_number, by_side) {
        (Some(a), Some(b)) if a != b => None,
        (None, None) => named.then_some(down),
        // "Descending" next to stated ends would say the same thing twice.
        (a, b) => a.or(b).filter(|_| !down),
    }
}

// Brings every way of pointing at a place down to one symbol: "@1" for
// somebody's place, "#1.2" for the place of an item, "=3" for a number,
// "it" for the place spoken of before; and the two sides to "lo" and "hi".
fn refer(line: &str, sides: Option<&(String, String)>, n: usize) -> String {
    let mut out: Vec<&str> = Vec::new();
    for token in line.split(' ') {
        out.push(match sides {
            Some((lo, _)) if token == lo => "lo",
            Some((_, hi)) if token == hi => "hi",
            _ => token,
        });
    }
    let line = out.join(" ");
    let line = re!(r"\bo(\d) slot\b").replace_all(&line, "=$1");
    let line = line.replace("last slot", &format!("={n}"));
    // "The first or the last drawer."
    let line = re!(r"\bo(\d) (or|nor|&) =").replace_all(&line, "=$1 $2 =");
    let line = re!(r"\bslot (?:num )?(\d)\b").replace_all(&line, "=$1");
    let line = re!(r"\bnum (\d)\b").replace_all(&line, "=$1");
    let line = re!(r"(@\d)(?: 's)?(?: slot)?(?: num)?").replace_all(&line, "$1");
    let line = re!(r"(?:slot )?(#1\.\d)(?: 's)?(?: slot)?(?: num)?").replace_all(&line, "$1");
    let line = re!(r"\bit(?: slot)?(?: num)?").replace_all(&line, "it");
    line.into_owned()
}
