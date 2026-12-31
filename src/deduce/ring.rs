//! Seating round a circular table: who sits where from clues about
//! neighbours, opposite seats and clockwise order.

use super::text::{self, group, Doc, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Clue, Span, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    (
        "opposite|opposite to|across from|across the table from|diametrically opposite|right opposite|right across from|facing|faces",
        "opp",
    ),
    (
        "next to|beside|adjacent to|alongside|neighbour|neighbor|neighbours|neighbors|side by side|right next to|right beside|adjacent|neighbouring|neighboring",
        "beside",
    ),
    // Left and right depend on which way people face, so they stay unread.
    ("left|left-hand", "lft"),
    ("right|right-hand", "rgt"),
    ("separated by|separated", "sep"),
    ("together", "beside eo"),
    ("each other|one another", "eo"),
    ("clockwise", "cw"),
    (
        "anticlockwise|anti-clockwise|counterclockwise|counter-clockwise",
        "acw",
    ),
    ("immediately|directly|just|straight|next|immediate", "adj"),
    (
        "everyone|everybody|all|each of them|all of them|each|every one of them|all of whom|each of whom",
        "all",
    ),
    ("next one|very next one", "adj seat"),
    ("after|following", "aft"),
    ("before|preceding", "bef"),
    ("right after|right following", "adj aft"),
    ("right before|right preceding", "adj bef"),
    ("flanked by", "btw"),
    (
        "seat|seats|chair|chairs|place|places|spot|spots|position|positions|stool|stools|person|people",
        "seat",
    ),
    ("between|in between", "btw"),
    ("them|they", "them"),
    ("apart|away", "apart"),
    ("none of|none", "none"),
    ("both", "both"),
    (
        "starting with|starting from|starting at|beginning with|beginning from|beginning at|start with|start from|begin with|start at|begin at",
        "start",
    ),
    ("where", "where"),
    ("order|what order|which order|in what order|in which order", "order"),
    (
        "circular|circle|ring|round table|round a table|around a table",
        "ring",
    ),
    ("evenly spaced|equally spaced|at equal intervals|equal intervals", ""),
    (
        "all facing the centre|all facing the center|all facing the middle|all facing inwards|all facing inward|facing the centre|facing the center|facing the middle|facing inwards|facing inward|all face the centre|all face the center|all face inwards|all face inward|face the centre|face the center",
        "inward",
    ),
    (
        "sits|sit|is seated|are seated|is sitting|are sitting|sat|seated|sitting|is|are|was|were|does|do|did|in|at|of|from|to|on|table|round the table|around the table|round|around|has|have|as|takes|take|took|occupies|occupy|comes|come|placed|positioned|located|found|settles|settled|there|going|moving|proceeding|reading|working|heading|continuing|counting|then|and going|and moving|and proceeding|and reading|and working|and heading",
        "",
    ),
];

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[text::TURN, WORDS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::REPLY, WORDS, text::BASE]));

pub(super) fn solve(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &CLUES)?;
    let n = doc.people.len();
    if !(3..=8).contains(&n) {
        return None;
    }
    let reader = |lexicon| Reader {
        people: &doc.people,
        values: &[],
        extra: &[],
        lexicon,
    };
    let read = |clause: &str, subject: Option<usize>| clause_of(clause, subject, n);
    // Turning the whole table changes nothing, so the first person is pinned.
    let mut clues = vec![Clue::At(Who::Person(0), 1)];
    let mut nouns: Vec<String> = Vec::new();
    let mut round = false;
    for line in &doc.body {
        let words = vet::turned(&line.words);
        if vet::sidelong(&words) {
            return None;
        }
        let said = reader(&CLUES).read(&words);
        // "A's seat" and "A's" are where A sits.
        let said = re!(r"(@\d) 's(?: seat)?")
            .replace_all(&said, "$1")
            .into_owned();
        // "The next person clockwise from B is A."
        let said = re!(r"^(adj(?: seat)?|\d seat) (cw|acw) (@\d) (@\d)$")
            .replace(&said, "$4 $1 $2 $3")
            .into_owned();
        // "The person right after B is A."
        let said = re!(r"\bseat adj (aft|bef) (@\d) (@\d)").replace_all(&said, "$3 adj $1 $2");
        // "A has B as a neighbour", "A has neither B nor C as a neighbour".
        let said =
            re!(r"^(@\d) ((?:neither |both |either )?@\d(?: (?:, |& |nor |or )+@\d)*) beside$")
                .replace(&said, "$1 beside $2");
        // "Going clockwise, A comes right after B": A is the next one
        // that way. The direction holds for every clause of the sentence.
        let said = match re!(r"^(cw|acw) , (.+)$").captures(&said) {
            Some(caps) if re!(r"@\d adj (?:aft|bef) @\d").is_match(group(&caps, 2)) => {
                let way = group(&caps, 1);
                let after = re!(r"(@\d) adj aft (@\d)")
                    .replace_all(group(&caps, 2), format!("$1 adj {way} $2"));
                re!(r"(@\d) adj bef (@\d)")
                    .replace_all(&after, format!("$2 adj {way} $1"))
                    .into_owned()
            }
            _ => said.into_owned(),
        };
        let said = re!(r"^(@\d) adj aft (@\d) (cw|acw)$").replace(&said, "$1 adj $3 $2");
        let said = re!(r"^(cw|acw) , (@\d) adj bef (@\d)$").replace(&said, "$3 adj $1 $2");
        let said = re!(r"^(@\d) adj bef (@\d) (cw|acw)$")
            .replace(&said, "$2 adj $3 $1")
            .into_owned();
        if !text::speaks(&said, &[]) {
            return None;
        }
        if let (Some(clue), None) = (text::compound(&said, None, 4, &read), &line.quote) {
            clues.push(clue);
            continue;
        }
        // Scene-setting comes before the clues and names the round table.
        let fine = clues.len() == 1 && line.quote.is_none();
        text::scene(&said, n, &["ring", "seat", "inward", "all"]).filter(|_| fine)?;
        round |= said.split(' ').any(|t| t == "ring");
        nouns.extend(text::unknown(&said).map(str::to_string));
    }
    if clues.len() < 2 || !round {
        return None;
    }
    let question = doc.question.as_ref().map(|q| reader(&CLUES).read(q));
    let reply = reader(&REPLIES).read(&doc.reply);
    let name = |at: usize| doc.people.get(at).map(String::as_str);
    // The person `steps` seats clockwise from `from`.
    let seat =
        |w: &world::World, from: usize, steps: usize| w.holder(0, (w.value(0, from)? + steps) % n);
    if text::name_only(&reply, &nouns) {
        let question = question.as_deref()?;
        // "Who is A's clockwise neighbour?" names the person first.
        let caps = re!(r"^who (.+) @(\d)()$")
            .captures(question)
            .or_else(|| re!(r"^who ()@(\d) 's (.+)$").captures(question))?;
        let steps = offset(&format!("{}{}", group(&caps, 1), group(&caps, 3)), n)?;
        let from = text::digit(group(&caps, 2))?;
        let who = world::decide(n, 1, &clues, |w| seat(w, from, steps))?;
        return name(who).map(str::to_string);
    }
    // Everybody in turn: the question and the instruction between them
    // name one person to start from and one direction.
    let (stated, order) = text::array_reply(&reply, &nouns)?;
    let order = order.as_str();
    let (mut from, mut clockwise) = (None, None);
    for token in question
        .as_deref()
        .unwrap_or("")
        .split(' ')
        .chain(order.split(' '))
    {
        match token {
            "cw" | "acw" if clockwise.is_none() => clockwise = Some(token == "cw"),
            "" | "start" | "who" | "where" | "which" | "seat" | "&" | "," | "that" | "order"
            | "o1" | "-" | ":" | "all" | "them" => {}
            // "The eight people in clockwise order."
            _ if text::count(token) == Some(n) => {}
            // The only other words allowed name the group.
            _ if token
                .strip_prefix('?')
                .is_some_and(|word| text::member(word, &nouns)) => {}
            _ => {
                let person = token.strip_prefix('@').and_then(text::digit)?;
                if from.replace(person).is_some() {
                    return None;
                }
            }
        }
    }
    let (from, clockwise) = (from?, clockwise?);
    let step = if clockwise { 1 } else { n - 1 };
    if stated.is_some_and(|s| s != n) {
        return None;
    }
    let order = world::decide(n, 1, &clues, |w| {
        (0..n)
            .map(|at| seat(w, from, at * step))
            .collect::<Option<Vec<_>>>()
    })?;
    text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
}

// How many seats clockwise a described seat is from the person named after it.
fn offset(said: &str, n: usize) -> Option<usize> {
    if re!("^(?:seat )?(?:adj |= )?opp$").is_match(said) {
        return n.is_multiple_of(2).then_some(n / 2);
    }
    let caps = re!(r"^(?:seat )?(?:adj(?: seat)?|(\d) seat|o(\d)) (cw|acw)$|^()()(cw|acw) beside$")
        .captures(said)?;
    let steps = match caps
        .get(1)
        .or(caps.get(2))
        .filter(|m| !m.as_str().is_empty())
    {
        Some(word) => text::count(word.as_str()).filter(|k| (1..n).contains(k))?,
        None => 1,
    };
    let way = caps.get(3).or(caps.get(6))?.as_str();
    Some(if way == "cw" { steps } else { n - steps })
}

fn beside(a: Who, b: Who) -> Clue {
    Clue::Gap {
        a,
        b,
        lo: 1,
        hi: 1,
        span: Span::RoundApart,
    }
}

fn clause_of(clause: &str, subject: Option<usize>, n: usize) -> Option<(Clue, Option<usize>)> {
    let person = |caps: &regex::Captures, at: usize| text::digit(group(caps, at));
    if let Some(caps) =
        re!(r"^@(\d) & @(\d) (not )?(?:both )?((?:adj |= )?opp|(?:adj )?beside)(?: eo)?$")
            .captures(clause)
    {
        let said = format!("{} @{}", group(&caps, 4), group(&caps, 2));
        let clue = tail(person(&caps, 1)?, &said, n)?;
        return Some((clue.when(caps.get(3).is_some()), None));
    }
    // How many sit between two people, counted the shorter way round.
    if let Some(caps) = re!(r"^(?:= )?(\d) (?:\?([a-z]+) |seat )?btw @(\d) & @(\d)$")
        .captures(clause)
        .or_else(|| {
            re!(r"^()()@(\d) & @(\d) (?:= )?(\d)(?: \?([a-z]+)| seat)? btw them$").captures(clause)
        })
        .or_else(|| {
            re!(r"^()()@(\d) & @(\d) sep (?:= )?(\d) (?:\?([a-z]+)|seat)$").captures(clause)
        })
    {
        // The second wording holds the count and its noun after the names.
        let (count, noun) = match caps.get(5) {
            Some(count) => (count.as_str(), group(&caps, 6)),
            None => (group(&caps, 1), group(&caps, 2)),
        };
        let gap = text::count(count)? + 1;
        let apart = i32::try_from(gap.min(n.checked_sub(gap)?)).ok()?;
        let (a, b) = (
            Who::Person(person(&caps, 3)?),
            Who::Person(person(&caps, 4)?),
        );
        let fine = apart >= 1 && !text::measure(noun);
        return fine.then_some((
            Clue::Gap {
                a,
                b,
                lo: apart,
                hi: apart,
                span: Span::RoundApart,
            },
            None,
        ));
    }
    // "None of A, B and C sits next to D" and "Neither A nor B ...".
    if let Some(caps) =
        re!(r"^(?:none|neither) (@\d(?: (?:, |& |, & |nor |or |, or )@\d)+) (.+)$").captures(clause)
    {
        let rest = group(&caps, 2);
        let plain = !rest.contains("not") && !rest.contains("neither") && !rest.contains("none");
        let each: Option<Vec<Clue>> = text::listed(group(&caps, 1))?
            .into_iter()
            .map(|who| tail(who, rest, n).map(Clue::not))
            .collect();
        return each.filter(|_| plain).map(|all| (Clue::All(all), None));
    }
    let (who, rest) = match re!(r"^@(\d) (.+)$").captures(clause) {
        Some(caps) => (person(&caps, 1)?, caps.get(2)?.as_str()),
        None => (subject?, clause),
    };
    Some((tail(who, rest, n)?, Some(who)))
}

fn tail(who: usize, rest: &str, n: usize) -> Option<Clue> {
    let me = Who::Person(who);
    let caps = re!("^(not )?(.+)$").captures(rest)?;
    let negated = caps.get(1).is_some();
    let said = group(&caps, 2);
    let person = |caps: &regex::Captures, at: usize| text::digit(group(caps, at)).map(Who::Person);
    let clue = if let Some(caps) =
        re!(r"^(?:seat )?(?:adj )?beside (?:either |any )?(@\d(?: , @\d)+(?: ,)? or @\d)$")
            .captures(said)
            .filter(|_| negated)
    {
        // "Not next to B, C or D": next to none of them.
        let others = text::listed(group(&caps, 1))?;
        Clue::Any(
            others
                .into_iter()
                .map(|other| beside(me, Who::Person(other)))
                .collect(),
        )
    } else if let Some(caps) =
        re!(r"^(?:seat )?(?:adj )?beside neither (@\d(?: , @\d)+(?: ,)? nor @\d)$")
            .captures(said)
            .filter(|_| !negated)
    {
        // "Next to neither B, C nor D."
        let others = text::listed(group(&caps, 1))?;
        let each = others
            .into_iter()
            .map(|other| beside(me, Who::Person(other)).not());
        Clue::All(each.collect())
    } else if let Some(caps) =
        re!(r"^(?:seat )?(?:adj )?beside (neither |both |either )?@(\d)(?: (&|nor|or) @(\d))?$")
            .captures(said)
    {
        let first = beside(me, person(&caps, 2)?);
        match (group(&caps, 1), group(&caps, 3)) {
            ("", "") => first,
            // "Not next to A and B" could deny either one or both.
            ("" | "both ", "&") if !negated => {
                Clue::All(vec![first, beside(me, person(&caps, 4)?)])
            }
            ("neither ", "nor") if !negated => {
                Clue::All(vec![first.not(), beside(me, person(&caps, 4)?).not()])
            }
            // "Not next to either B or C": the denial comes below.
            ("either " | "", "or") if negated => {
                Clue::Any(vec![first, beside(me, person(&caps, 4)?)])
            }
            _ => return None,
        }
    } else if let Some(caps) = re!(r"^(?:adj )?btw @(\d) & @(\d)$").captures(said) {
        Clue::All(vec![
            beside(me, person(&caps, 1)?),
            beside(me, person(&caps, 2)?),
        ])
    } else if let Some(caps) = re!(r"^'s beside @(\d) & @(\d)$").captures(said) {
        // "A's neighbours are B and C."
        Clue::All(vec![
            beside(me, person(&caps, 1)?),
            beside(me, person(&caps, 2)?),
        ])
    } else if let Some(caps) = re!(r"^@(\d) 's ((?:cw|acw) beside)$").captures(said) {
        // "A is B's clockwise neighbour".
        turn(me, person(&caps, 1)?, offset(group(&caps, 2), n)?)?
    } else if let Some(caps) = re!(r"^'s ((?:cw|acw) beside) @(\d)$").captures(said) {
        // "A's clockwise neighbour is B" puts B next round from A.
        turn(person(&caps, 2)?, me, offset(group(&caps, 1), n)?)?
    } else {
        let caps = re!(r"^(.+) @(\d)$").captures(said)?;
        turn(me, person(&caps, 2)?, offset(group(&caps, 1), n)?)?
    };
    Some(clue.when(negated))
}

// `a` sits `steps` seats clockwise from `b`.
fn turn(a: Who, b: Who, steps: usize) -> Option<Clue> {
    let steps = i32::try_from(steps).ok()?;
    Some(Clue::Gap {
        a,
        b,
        lo: steps,
        hi: steps,
        span: Span::Round,
    })
}
