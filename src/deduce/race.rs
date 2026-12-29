//! Finishing orders: who came where in a race, from clues that place the
//! runners relative to each other.

use super::text::{self, group, Doc, Lexicon, Reader, Table};
use super::world::{self, Clue, Span, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    (
        "ahead of|in front of|before|earlier than|above|higher than|sooner than|faster than|quicker than|better than|higher up than",
        "<",
    ),
    (
        "behind|after|later than|below|lower than|slower than|worse than|further back than",
        ">",
    ),
    (
        "beat|beats|defeated|outran|outpaced|preceded|outsprinted|outswam|outrode|outrowed|outsailed|pipped",
        "beat",
    ),
    ("lost to|was beaten by|were beaten by|trailed", "lostto"),
    ("only", "="),
    ("top", "top"),
    (
        "immediately|directly|right|just|straight|next|the very next|very next",
        "adj",
    ),
    ("place|places|position|positions|spot|spots", "pl"),
    ("between|in between", "btw"),
    ("separated|separate|separates|separating", "sep"),
    ("apart", "apart"),
    ("each other|one another", "eo"),
    (
        "consecutive|adjacent|back to back|next to each other|next to one another",
        "near",
    ),
    (
        "starting with|beginning with|starting from|beginning from|start with|begin with",
        "",
    ),
    ("last|at the back|bottom|slowest|at the rear|brought up the rear", "last"),
    ("won|win|wins|winning|victorious|triumphed", "won"),
    ("winner|fastest|quickest|victor|champion|first-placed", "o1"),
    ("runner-up", "o2"),
    ("last-placed|tail-ender|backmarker", "last"),
    ("sandwiched between|somewhere between", "btw"),
    ("no|without|nobody|no one|none", "no"),
    (
        "tie|ties|tied|tying|shared|share|shares|sharing|same|dead heat|dead heats|joint|equal|level|together",
        "tie",
    ),
    ("different|distinct", "distinct"),
    ("them|they", "them"),
    ("every|each|all|everyone|everybody", "all"),
    ("both", "both"),
    (
        "order|what order|which order|in what order|in which order|finishing order|order of finish|order of finishing",
        "order",
    ),
    ("where", "where"),
    ("whoever", "who"),
    (
        "at the finish|at the finish line|at the end|at the line|at the tape|in the finishing order|in the final order|in the results|in the final standings|in the standings|in the final classification|overall",
        "",
    ),
    (
        "somewhere|finished|finish|finishes|finishing|came|come|comes|came in|come in|was|is|were|are|placed|ended|ended up|end up|crossed|crossing|line|took|takes|got|did|does|do|in|by|of|there|home|in turn|also|too|had|has|have|been|with|any|across|over|race|event|contest|competition|finisher|finishers|to|arrived|arrives|arriving|arrive|reached|ranked|claimed|claims|secured|earned|wound up|the finish|finish line|the tape|classified|result|results",
        "",
    ),
];

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[text::TURN, WORDS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::REPLY, WORDS, text::BASE]));

// Words that join the two ends of an order: "first to last".
const RANGE: [&str; 5] = ["to", "through", "until", "ending", "ends"];

/// What the reply should hold.
enum Ask {
    /// Who took one place, counted from zero.
    Place(usize),
    /// Everybody, from first to last or the other way round.
    Order { reversed: bool },
}

pub(super) fn solve(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &CLUES)?;
    let n = doc.people.len();
    if !(2..=8).contains(&n) {
        return None;
    }
    let reader = |lexicon| Reader {
        people: &doc.people,
        values: &[],
        extra: &[],
        lexicon,
    };
    let read = |clause: &str, subject: Option<usize>| clause_of(clause, subject, n);
    let mut clues = Vec::new();
    let mut nouns: Vec<String> = Vec::new();
    let mut lead = text::Lead::default();
    for line in &doc.body {
        let mut said = reader(&CLUES).read(&line.words);
        if !lead.admits(&said, &[]) {
            return None;
        }
        // "A beat B, who beat C": the "who" is the one named just before.
        said = re!(r"^(.*@(\d)) , who (.+)$")
            .replace(&said, "$1 , & @$2 $3")
            .into_owned();
        // "won the regatta": the event is one of the opening's own words.
        for noun in &nouns {
            said = said.replace(&format!("won ?{noun}"), "won");
        }
        if let (Some(clue), None) = (text::compound(&said, None, 4, &read), &line.quote) {
            clues.push(clue);
            continue;
        }
        // Scene-setting comes before the clues. It may say that nobody
        // tied; any other mention of a tie is a different puzzle.
        let plain = re!(r"\b(?:which )?no (?:2 )?(?:them )?(?:\?[a-z]+ )?tie(?: pl)?")
            .replace_all(&said, "");
        let fine = clues.is_empty() && line.quote.is_none();
        text::scene(&plain, n, &["pl", "distinct", "them", "all", "eo"]).filter(|_| fine)?;
        nouns.extend(text::unknown(&plain).map(str::to_string));
    }
    if clues.is_empty() {
        return None;
    }
    // A word a clue counts ("one runner between") names the group too.
    for line in &doc.body {
        let said = reader(&CLUES).read(&line.words);
        nouns.extend(text::unknown(&said).map(str::to_string));
    }
    let question = doc.question.as_ref().map(|q| reader(&CLUES).read(q));
    let reply = reader(&REPLIES).read(&doc.reply);
    // "First to last" is a range. Without the "to", "first place last"
    // would put the winner at the end.
    let ranged = doc.reply.iter().enumerate().any(|(at, word)| {
        let has = |part: Option<&[String]>, end: Option<usize>| {
            let part = reader(&REPLIES).read(part.unwrap_or_default());
            part.split(' ')
                .any(|token| place(token, n).is_some() && place(token, n) == end)
        };
        RANGE.contains(&word.as_str())
            && has(doc.reply.get(..at), Some(0))
            && has(doc.reply.get(at + 1..), n.checked_sub(1))
    });
    // "To first" alone names where the list ends, not where it starts.
    let lopsided = doc.reply.iter().enumerate().any(|(at, word)| {
        let ends = |part: Option<&[String]>| {
            let part = reader(&REPLIES).read(part.unwrap_or_default());
            part.split(' ')
                .filter_map(|token| place(token, n))
                .any(|at| at == 0 || at + 1 == n)
        };
        RANGE.contains(&word.as_str())
            && !ends(doc.reply.get(..at))
            && ends(doc.reply.get(at + 1..))
    });
    let ask = asked(question.as_deref(), &reply, ranged, n, &nouns)?;
    if lopsided && matches!(ask, Ask::Order { .. }) {
        return None;
    }
    let name = |at: usize| doc.people.get(at).map(String::as_str);
    match ask {
        Ask::Place(place) => {
            let who = world::decide(n, 1, &clues, |w| w.holder(0, place))?;
            name(who).map(str::to_string)
        }
        Ask::Order { reversed } => {
            let mut order = world::decide(n, 1, &clues, |w| {
                (0..n).map(|at| w.holder(0, at)).collect::<Option<Vec<_>>>()
            })?;
            if reversed {
                order.reverse();
            }
            text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
        }
    }
}

fn place(word: &str, n: usize) -> Option<usize> {
    match word {
        "last" => n.checked_sub(1),
        "won" => Some(0),
        _ => word
            .strip_prefix('o')
            .and_then(text::count)
            .filter(|at| (1..=n).contains(at))
            .map(|at| at - 1),
    }
}

// The question and the reply instruction together say what is wanted.
fn asked(
    question: Option<&str>,
    reply: &str,
    ranged: bool,
    n: usize,
    nouns: &[String],
) -> Option<Ask> {
    let member = |word: &str| word.is_empty() || text::member(word, nouns);
    let one = re!(r"^(?:who|which \?([a-z]+)) (?:(o\d|last)(?: pl)?|(won))$");
    if let Some(caps) = question.and_then(|q| one.captures(q)) {
        let fine = text::name_only(reply, nouns) && text::harmless(group(&caps, 1));
        let word = caps.get(2).or(caps.get(3))?.as_str();
        return place(word, n).filter(|_| fine).map(Ask::Place);
    }
    // "Give the name of whoever finished third."
    if let (None, Some(caps)) = (
        question,
        re!(r"^names(?: \?([a-z]+))? who (?:(o\d|last)(?: pl)?|(won))$").captures(reply),
    ) {
        let word = caps.get(2).or(caps.get(3))?.as_str();
        return place(word, n)
            .filter(|_| member(group(&caps, 1)))
            .map(Ask::Place);
    }
    let whole = question.is_none_or(|q| {
        re!(r"^(?:(?:which )?order(?: (\d))?(?: them| \?([a-z]+))?|who where|who which pl)$")
            .captures(q)
            .is_some_and(|caps| {
                let count = caps
                    .get(1)
                    .is_none_or(|m| text::count(m.as_str()) == Some(n));
                count && text::harmless(group(&caps, 2))
            })
    });
    let (stated, order) = text::array_reply(reply)?;
    let order = order.as_str();
    if !whole || stated.is_some_and(|s| s != n) {
        return None;
    }
    // The order must be the finishing order; "winner first" and
    // "last to first" say which end comes first.
    let mut ends = Vec::new();
    let mut named = false;
    for token in order.split(' ').filter(|t| !t.is_empty()) {
        match token {
            "order" => named = true,
            "," | "pl" | "-" | ":" | "them" | "(" | ")" | "&" | "who" => {}
            // The only other words an order may hold name the group.
            _ if token
                .strip_prefix('?')
                .is_some_and(|word| text::member(word, nouns)) => {}
            _ => ends.push(place(token, n).filter(|at| *at == 0 || *at + 1 == n)? == 0),
        }
    }
    let reversed = match ends.as_slice() {
        [] if named => false,
        // "Starting with the winner", "winner first", "first to last".
        [true] | [true, true] => false,
        [true, false] if ranged => false,
        // "Last place first", "from last to first".
        [false, true] => true,
        _ => return None,
    };
    Some(Ask::Order { reversed })
}

// A limit on a count: "exactly two", "at least two", "at most two".
fn bounds(how: &str, k: i32, top: i32) -> (i32, i32) {
    match how {
        ">=" => (k, top),
        "<=" => (1, k),
        _ => (k, k),
    }
}

fn clause_of(clause: &str, subject: Option<usize>, n: usize) -> Option<(Clue, Option<usize>)> {
    let person = |caps: &regex::Captures, at: usize| text::digit(group(caps, at)).map(Who::Person);
    let number = |caps: &regex::Captures, at: usize| {
        text::count(group(caps, at)).and_then(|k| i32::try_from(k).ok())
    };
    let apart = |a: Who, b: Who, (lo, hi): (i32, i32)| Clue::Gap {
        a,
        b,
        lo,
        hi,
        span: Span::Apart,
    };
    // How many finished between two people: the pair may stand anywhere
    // in the clause, and what is left gives the count and what is counted.
    if let Some(pair) = re!(r"@(\d) & @(\d)").captures(clause) {
        let whole = pair.get(0)?;
        let rest = format!(
            "{} {}",
            clause.get(..whole.start())?.trim(),
            clause.get(whole.end()..)?.trim()
        );
        let counted = re!(
            r"^(?:(btw|sep) )?(?:(=|>=|<=) )?(\d)(?: (?:\?([a-z]+)|(pl)|them))?(?: (btw|sep))?(?: them)?$"
        )
        .captures(rest.trim());
        if let Some(caps) = counted {
            let link = caps.get(1).or(caps.get(6))?.as_str();
            let doubled = caps.get(1).is_some() && caps.get(6).is_some();
            // "Separated by two places" could also mean two places apart.
            let vague = link == "sep" && (caps.get(5).is_some() || caps.get(4).is_none());
            if doubled || vague || text::measure(group(&caps, 4)) {
                return None;
            }
            let limits = bounds(group(&caps, 2), number(&caps, 3)? + 1, i32::MAX);
            return Some((apart(person(&pair, 1)?, person(&pair, 2)?, limits), None));
        }
    }
    if let Some(caps) =
        re!(r"^@(\d) & @(\d) (?:(?:(=|>=|<=) )?(\d) pl apart|(near)(?: pl)?)$").captures(clause)
    {
        let limits = match caps.get(5) {
            Some(_) => (1, 1),
            None => bounds(group(&caps, 3), number(&caps, 4)?, i32::MAX),
        };
        return Some((apart(person(&caps, 1)?, person(&caps, 2)?, limits), None));
    }
    if let Some(caps) = re!(r"^neither @(\d) nor @(\d) (.+)$").captures(clause) {
        let rest = group(&caps, 3);
        let plain = !rest.contains("not") && !rest.contains("neither");
        let both = [
            tail(text::digit(group(&caps, 1))?, rest, n)?.not(),
            tail(text::digit(group(&caps, 2))?, rest, n)?.not(),
        ];
        return plain.then(|| (Clue::All(both.into()), None));
    }
    // Several people share what follows: "A and B both finished ahead of C".
    if let Some(caps) =
        re!(r"^(?:both )?(@\d(?: (?:, |& |, & )@\d)+) (?:both )?(.+)$").captures(clause)
    {
        let rest = group(&caps, 2);
        let plain = !rest.contains("not") && !rest.contains("neither");
        let each: Option<Vec<Clue>> = text::listed(group(&caps, 1))?
            .into_iter()
            .map(|who| tail(who, rest, n))
            .collect();
        return each.filter(|_| plain).map(|all| (Clue::All(all), None));
    }
    // "Exactly two swimmers finished ahead of A" gives A's place. Without
    // a noun it could carry on about the last person named, so it must
    // open the sentence.
    if let Some(caps) =
        re!(r"^(?:(=|>=|<=) )?(\d|no)(?: \?([a-z]+)| them)? (<|>) @(\d)$").captures(clause)
    {
        let open = subject.is_none() || caps.get(3).is_some() || group(&caps, 2) == "no";
        if !open || text::measure(group(&caps, 3)) {
            return None;
        }
        let k = match group(&caps, 2) {
            "no" => 0,
            word => text::count(word).filter(|k| *k < n)?,
        };
        let fits = |ahead: usize| match group(&caps, 1) {
            ">=" => ahead >= k,
            "<=" => ahead <= k,
            _ => ahead == k,
        };
        // With k people behind, n - 1 - k are ahead.
        let ahead = |at: usize| {
            if group(&caps, 4) == "<" {
                at
            } else {
                n - 1 - at
            }
        };
        let set = (0..n)
            .filter(|at| fits(ahead(*at)))
            .fold(0u32, |set, at| set | 1 << at);
        let who = Who::Person(text::digit(group(&caps, 5))?);
        return Some((Clue::At(who, set), None));
    }
    let (who, rest) = match re!(r"^@(\d) (.+)$").captures(clause) {
        Some(caps) => (text::digit(group(&caps, 1))?, caps.get(2)?.as_str()),
        None => (subject?, clause),
    };
    Some((tail(who, rest, n)?, Some(who)))
}

// What is said about one runner once the name is taken off.
fn tail(who: usize, rest: &str, n: usize) -> Option<Clue> {
    let me = Who::Person(who);
    let caps = re!("^(not )?(.+)$").captures(rest)?;
    let negated = caps.get(1).is_some();
    // "Beat" says who was ahead, but "just beat" says nothing of places.
    let said = match group(&caps, 2).split_once(' ') {
        Some(("beat", others)) => format!("< {others}"),
        Some(("lostto", others)) => format!("> {others}"),
        _ => group(&caps, 2).to_string(),
    };
    let said = said.as_str();
    let at = |word: &str| place(word, n).map(|at| Clue::At(me, 1 << at));
    let ordered = |ahead: bool, other: Who| if ahead { (me, other) } else { (other, me) };
    let clue = if let Some(caps) =
        re!(r"^(?:(o\d|last)(?: pl)?|(won))(?: or (o\d|last)(?: pl)?)?$").captures(said)
    {
        let first = at(caps.get(1).or(caps.get(2))?.as_str())?;
        match caps.get(3) {
            Some(other) => Clue::Any(vec![first, at(other.as_str())?]),
            None => first,
        }
    } else if let Some(caps) = re!(r"^neither (o\d|last) nor (o\d|last)$").captures(said) {
        Clue::All(vec![at(group(&caps, 1))?.not(), at(group(&caps, 2))?.not()])
    } else if let Some(caps) = re!(r"^pl (\d)$").captures(said) {
        let k = text::count(group(&caps, 1)).filter(|k| (1..=n).contains(k))?;
        Clue::At(me, 1 << (k - 1))
    } else if let Some(caps) = re!(r"^(top|last) (\d)(?: pl)?$").captures(said) {
        // "In the top three", "among the last two".
        let k = text::count(group(&caps, 2)).filter(|k| (1..n).contains(k))?;
        let first = (1u32 << k) - 1;
        let set = if group(&caps, 1) == "top" {
            first
        } else {
            first << (n - k)
        };
        Clue::At(me, set)
    } else if let Some(caps) =
        re!(r"^(?:(?:pl )?(adj)(?: pl)? )?(<|>) (?:both )?(@\d(?: (?:, |& |, & )@\d)*)$")
            .captures(said)
    {
        let others = text::listed(group(&caps, 3))?;
        if others.len() > 1 && (negated || caps.get(1).is_some()) {
            return None;
        }
        let mut all = Vec::new();
        for other in others {
            let (front, back) = ordered(group(&caps, 2) == "<", Who::Person(other));
            all.push(match caps.get(1) {
                Some(_) => Clue::after(back, front, 1),
                None => Clue::later(back, front),
            });
        }
        match all.len() {
            1 => all.pop()?,
            _ => Clue::All(all),
        }
    } else if let Some(caps) = re!(r"^(?:(=|>=|<=) )?(\d)(?: pl)? (<|>) @(\d)$").captures(said) {
        let other = Who::Person(text::digit(group(&caps, 4))?);
        let (front, back) = ordered(group(&caps, 3) == "<", other);
        let k = i32::try_from(text::count(group(&caps, 2))?).ok()?;
        let (lo, hi) = bounds(group(&caps, 1), k, i32::MAX);
        Clue::Gap {
            a: back,
            b: front,
            lo,
            hi,
            span: Span::Signed,
        }
    } else {
        let caps = re!(r"^btw @(\d) & @(\d)$").captures(said)?;
        let one = Who::Person(text::digit(group(&caps, 1))?);
        let two = Who::Person(text::digit(group(&caps, 2))?);
        Clue::Any(vec![
            Clue::All(vec![Clue::later(me, one), Clue::later(two, me)]),
            Clue::All(vec![Clue::later(me, two), Clue::later(one, me)]),
        ])
    };
    Some(clue.when(negated))
}
