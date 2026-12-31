//! The second reading of finishing orders: each clue is read for the
//! people it names and the relation words between them.

use super::gist::{self, Form, Stmt};
use super::text::{self, group, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Clue, Span, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    (
        "ahead of|in front of|before|earlier than|above|higher than|sooner than|faster than|quicker than|better than|ahead|beat|beats|defeated|outran|outpaced|preceded|pipped|followed by|trailed by|finished before|came before",
        "ahd",
    ),
    (
        "behind|after|later than|below|lower than|slower than|worse than|lost to|beaten by|trailed|followed|preceded by|outpaced by|pipped by|defeated by",
        "bhd",
    ),
    (
        "immediately|directly|right|straight|next|the very next|very next|one place|one position|one spot",
        "adj",
    ),
    ("place|places|position|positions|spot|spots|rank|ranks|slot|slots", "pl"),
    (
        "between|in between|separated|separate|separates|separating|sandwiched between",
        "btw",
    ),
    (
        "consecutive|adjacent|back to back|back-to-back|next to each other|next to one another|successive|neighbouring|neighboring|side by side|one after the other|one straight after the other|one right after the other|one directly after the other|one immediately after the other|straight after one another|right after one another|one behind the other",
        "csc",
    ),
    ("last|slowest|bottom|at the back|at the rear|last-placed", "last"),
    (
        "won|win|wins|winning|winner|victor|champion|best|earliest|fastest|quickest|victorious|first-placed|came first",
        "o1",
    ),
    // "Just beat" may mean narrowly rather than by one place.
    ("just|only just", "just"),
    ("runner-up", "o2"),
    ("next to last|next to the last|last but one|last but two|second to last|second from last|one from last|second from the end|second from the back|last bar one", "!"),
    ("among the first|one of the first|in the first|among the leading|among the top|in the top|top|podium", "top"),
    ("among the last|in the last|one of the last|among the bottom|in the bottom", "last"),
    ("them|they|the two|the pair|those two", "them"),
    ("who|whom", "who"),
    ("both", "both"),
    ("not|never", "not"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or", "or"),
    ("either", "either"),
    ("and|but|while|whereas|and also", "&"),
    ("exactly|precisely", "="),
    ("at least|no fewer than", ">="),
    ("at most|no more than", "<="),
    (
        "person|people|competitor|competitors|runner|runners|athlete|athletes|rider|riders|swimmer|swimmers|racer|racers|finisher|finishers|others|entrant|entrants|contestant|contestants|participant|participants|crew|crews|driver|drivers|boat|boats|car|cars|horse|horses|player|players|skier|skiers|cyclist|cyclists|rower|rowers|paddler|paddlers|sailor|sailors",
        "ppl",
    ),
    (
        "in some order|in either order|in one order or the other|either way round|somewhere|finished|finish|finishes|finishing|came|come|comes|came in|come in|was|is|were|are|placed|ended|ended up|end up|crossed|crossing|cross|crosses|line|took|takes|got|did|does|do|in|by|of|there|home|in turn|also|too|had|has|have|been|with|across|over|race|event|contest|competition|to|arrived|arrives|arrive|reached|ranked|claimed|secured|earned|result|results|the|a|an|at|on|than|as|it|overall|eventually|order|standings|likewise|similarly|made|make|makes|held|holds|hold|occupy|occupies|occupied|that|this|so|then|final|finally|time|sheet|list|table|classification",
        "",
    ),
    ("one of", "oneof"),
];

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[gist::ASKER, WORDS]));
static ASKS: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::ASKER, gist::REQUEST, ENDS, WORDS]));

// How a list is laid out: "first to last", "the winner at the top".
const ENDS: Table = &[
    ("has to|have to|needs to|need to|want to|like to|asked to|invited to|is to|are to|to put|to give|to list|to write|to work|to reconstruct|to rebuild|to say|to find", ""),
    ("to|through|down to|until|down through", "upto"),
    ("at the beginning|at the start|at the front|at the top|at the head", "front"),
    ("at the end|at the bottom|ending with|ends with|end with|ending|finishing with", "rear"),
];

// Whether the ends a request names are those of a list from first to
// last: "from first to last" or "winner first", but not "winner last" or
// "the first and the last".
fn downward(tokens: &[&str], n: usize) -> bool {
    let bottom = format!("o{n}");
    let ends: String = tokens
        .iter()
        .enumerate()
        .filter_map(|(at, t)| match *t {
            // "Rank 1 to rank 7", and "1 to 7" by itself.
            "1" if tokens.get(at + 1) == Some(&"upto") => Some('F'),
            t if t == n.to_string()
                && tokens.iter().take(at).rev().find(|b| **b != "pl") == Some(&"upto") =>
            {
                Some('L')
            }
            "o1" => Some('F'),
            "last" => Some('L'),
            "upto" => Some('-'),
            "front" => Some('^'),
            "rear" => Some('_'),
            ";" => Some(';'),
            "names" | "arr" | "ppl" | "," | "&" | "(" | ")" => Some(' '),
            t if t == bottom => Some('L'),
            _ => None,
        })
        .collect();
    ends.split(';').all(|part| {
        let part = part.split_whitespace().collect::<Vec<_>>().join(" ");
        !part.contains(['F', 'L'])
            || re!(r"^(?:-+ )*(?:F+(?: ?- ?L+|\^(?: L+_)?)?(?: |$)(?:-+(?: |$))*)*$")
                .is_match(&part)
    })
}

type Carry = (usize, usize);

fn person(caps: &regex::Captures, at: usize) -> Option<usize> {
    text::digit(group(caps, at))
}

// The places a word for a place covers, as a set of bits.
fn places(word: &str, n: usize) -> Option<u32> {
    let at = match word {
        "last" => n.checked_sub(1)?,
        _ => {
            word.strip_prefix('o')
                .and_then(text::count)
                .filter(|at| (1..=n).contains(at))?
                - 1
        }
    };
    Some(1 << at)
}

fn range(how: &str, k: usize, n: usize) -> Option<(i32, i32)> {
    let k = i32::try_from(k).ok()?;
    let top = i32::try_from(n).ok()? - 1;
    Some(match how {
        ">=" => (k + 1, top),
        "<=" => (1, k + 1),
        _ => (k + 1, k + 1),
    })
    .filter(|(lo, hi)| lo <= hi && *hi <= top)
}

// `a` finished ahead of `b`, by exactly `steps` places when given.
fn ahead(a: usize, b: usize, steps: Option<usize>) -> Option<Clue> {
    let (a, b) = (Who::Person(a), Who::Person(b));
    Some(match steps {
        Some(steps) => Clue::after(b, a, i32::try_from(steps).ok()?),
        None => Clue::later(b, a),
    })
}

fn clause(said: &str, carry: Option<Carry>, n: usize) -> Option<(Clue, Option<Carry>)> {
    // "..., who beat C" speaks of the person named last; a clause with
    // no person in front goes on about the one before.
    let said = match (said.strip_prefix("who "), carry) {
        (Some(rest), Some((_, last))) => format!("@{last} {rest}"),
        (None, Some((subject, _))) if !said.starts_with('@') && !said.contains("them") => {
            let leads = [
                "ahd", "bhd", "adj", "not", "last", "neither", "either", "top", "=", "pl",
            ];
            let first = said.split(' ').next().unwrap_or("");
            let fits =
                leads.contains(&first) || first.starts_with('o') || first.parse::<usize>().is_ok();
            // "Three finished between ..." counts people; it is not a place.
            if !fits || said.contains("btw") {
                said.to_string()
            } else {
                format!("@{subject} {said}")
            }
        }
        _ => said.to_string(),
    };
    let said = said.as_str();
    let list = |text: &str| text::listed(text).filter(|l| !l.is_empty());
    if let Some(caps) =
        re!(r"^@(\d) (not )?(adj )?(ahd|bhd) (?:both )?(@\d(?: (?:, |& |, & )@\d)*)$")
            .captures(said)
    {
        let me = person(&caps, 1)?;
        let others = list(group(&caps, 5))?;
        let steps = caps.get(3).map(|_| 1);
        let mut all = Vec::new();
        for other in &others {
            let (front, back) = if group(&caps, 4) == "ahd" {
                (me, *other)
            } else {
                (*other, me)
            };
            all.push(ahead(front, back, steps)?);
        }
        let denied = caps.get(2).is_some();
        if (denied && all.len() > 1) || others.contains(&me) {
            return None;
        }
        let last = *others.last()?;
        let clue = if all.len() == 1 {
            all.pop()?
        } else {
            Clue::All(all)
        };
        return Some((clue.when(denied), Some((me, last))));
    }
    if let Some(caps) =
        re!(r"^(@\d(?: (?:, |& |, & )@\d)+) (?:both |all )?(adj )?(ahd|bhd) @(\d)$").captures(said)
    {
        let other = person(&caps, 4)?;
        let steps = caps.get(2).map(|_| 1);
        let mut all = Vec::new();
        for me in list(group(&caps, 1))? {
            let (front, back) = if group(&caps, 3) == "ahd" {
                (me, other)
            } else {
                (other, me)
            };
            all.push(ahead(front, back, steps)?);
        }
        // Two people cannot both be the one place ahead of a third.
        return (steps.is_none()).then_some((Clue::All(all), None));
    }
    if let Some(caps) = re!(r"^@(\d) (?:= )?(\d) pl (ahd|bhd) @(\d)$")
        .captures(said)
        .or_else(|| re!(r"^@(\d) ()(ahd|bhd) @(\d) (?:by )?(?:= )?(\d) pl$").captures(said))
    {
        let (me, other) = (person(&caps, 1)?, person(&caps, 4)?);
        let count = if group(&caps, 2).is_empty() {
            group(&caps, 5)
        } else {
            group(&caps, 2)
        };
        let steps = text::count(count).filter(|k| (1..n).contains(k))?;
        let (front, back) = if group(&caps, 3) == "ahd" {
            (me, other)
        } else {
            (other, me)
        };
        return Some((ahead(front, back, Some(steps))?, Some((me, other))));
    }
    // How many finished between two people.
    let between = [
        re!(r"^(?:(=|>=|<=) )?(\d) (?:ppl |pl )?btw @(\d) (?:& )?@(\d)$"),
        re!(r"^btw @(\d) & @(\d) (?:(=|>=|<=) )?(\d)(?: ppl| pl)?$"),
        re!(r"^@(\d) & @(\d) btw (?:(=|>=|<=) )?(\d)(?: ppl| pl)?$"),
        re!(r"^@(\d) & @(\d) (?:(=|>=|<=) )?(\d) (?:ppl |pl )?btw(?: them)?$"),
    ];
    for (at, pattern) in between.iter().enumerate() {
        if let Some(caps) = pattern.captures(said) {
            let (how, count, a, b) = if at == 0 { (1, 2, 3, 4) } else { (3, 4, 1, 2) };
            let (a, b) = (person(&caps, a)?, person(&caps, b)?);
            let (lo, hi) = range(group(&caps, how), text::count(group(&caps, count))?, n)?;
            let gap = Clue::Gap {
                a: Who::Person(a),
                b: Who::Person(b),
                lo,
                hi,
                span: Span::Apart,
            };
            return (a != b).then_some((gap, Some((a, b))));
        }
    }
    if let Some(caps) = re!(r"^(?:(=|>=|<=) )?(\d) (?:ppl |pl )?btw them$").captures(said) {
        let (a, b) = carry?;
        let (lo, hi) = range(group(&caps, 1), text::count(group(&caps, 2))?, n)?;
        let gap = Clue::Gap {
            a: Who::Person(a),
            b: Who::Person(b),
            lo,
            hi,
            span: Span::Apart,
        };
        return Some((gap, carry));
    }
    if let Some(caps) = re!(r"^@(\d) (?:& |, )@(\d) (not )?(?:both )?csc$")
        .captures(said)
        .or_else(|| re!(r"^@(\d) (not )?csc @(\d)$").captures(said))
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
        let gap = Clue::Gap {
            a: Who::Person(*a),
            b: Who::Person(*b),
            lo: 1,
            hi: 1,
            span: Span::Apart,
        };
        return (a != b).then_some((gap.when(gist::has(said, "not")), Some((*a, *b))));
    }
    // One person and the places they did or did not take.
    if let Some(caps) = re!(r"^@(\d) (not )?(last|o\d)(?: pl)?$").captures(said) {
        let me = person(&caps, 1)?;
        let at = Clue::At(Who::Person(me), places(group(&caps, 3), n)?);
        return Some((at.when(caps.get(2).is_some()), Some((me, me))));
    }
    if let Some(caps) = re!(r"^(last|o\d)(?: pl)? @(\d)$").captures(said) {
        let me = person(&caps, 2)?;
        return Some((
            Clue::At(Who::Person(me), places(group(&caps, 1), n)?),
            Some((me, me)),
        ));
    }
    if let Some(caps) = re!(r"^@(\d) (not )?pl (\d)$").captures(said) {
        let me = person(&caps, 1)?;
        let at = text::count(group(&caps, 3)).filter(|k| (1..=n).contains(k))?;
        let clue = Clue::At(Who::Person(me), 1 << (at - 1));
        return Some((clue.when(caps.get(2).is_some()), Some((me, me))));
    }
    if let Some(caps) = re!(r"^@(\d) (not )?(top|o1|last) (\d)$").captures(said) {
        let me = person(&caps, 1)?;
        let k = text::count(group(&caps, 4)).filter(|k| (1..n).contains(k))?;
        let front = (1u32 << k) - 1;
        let set = if group(&caps, 3) == "last" {
            front << (n - k)
        } else {
            front
        };
        return Some((
            Clue::At(Who::Person(me), set).when(caps.get(2).is_some()),
            Some((me, me)),
        ));
    }
    if let Some(caps) =
        re!(r"^@(\d) (neither|either|not)? ?(last|o\d)(?: pl)? (nor|or) (last|o\d)(?: pl)?$")
            .captures(said)
    {
        let me = person(&caps, 1)?;
        let set = places(group(&caps, 3), n)? | places(group(&caps, 5), n)?;
        let denied = match (group(&caps, 2), group(&caps, 4)) {
            ("neither", "nor") | ("not", "or" | "nor") => true,
            ("either" | "", "or") => false,
            _ => return None,
        };
        return Some((Clue::At(Who::Person(me), set).when(denied), Some((me, me))));
    }
    if let Some(caps) = re!(r"^neither @(\d) nor @(\d) (last|o\d)(?: pl)?$").captures(said) {
        let set = places(group(&caps, 3), n)?;
        let each =
            [person(&caps, 1)?, person(&caps, 2)?].map(|p| Clue::At(Who::Person(p), set).not());
        return Some((Clue::All(each.into()), None));
    }
    None
}

/// The finishing order of a race with no ties.
pub(super) fn race(stmts: &[Stmt], names: &[String]) -> Option<String> {
    let n = names.len();
    if !(3..=8).contains(&n) || stmts.iter().any(|stmt| stmt.quote.is_some()) {
        return None;
    }
    let nouns = {
        let mut nouns = gist::group_nouns(stmts, n, &CLUES);
        nouns.extend(
            gist::called(stmts, names)
                .into_iter()
                .filter(|noun| !CLUES.knows(noun)),
        );
        gist::noun_forms(&nouns, "ppl")
    };
    let reader = |lexicon| Reader {
        people: names,
        values: &[],
        extra: &nouns,
        lexicon,
    };
    let read = |said: &str, carry: Option<Carry>| clause(said, carry, n);
    let mut clues = Vec::new();
    let mut asks: Vec<&Stmt> = Vec::new();
    let setting = gist::Scene {
        n,
        allowed: &["ppl", "pl", "them", "oneof"],
        numbers: &[],
        story: false,
        deed: false,
    };
    for stmt in stmts {
        let asking = gist::requests(stmt);
        let line = gist::careful(&reader(&CLUES), &stmt.words)
            .filter(|line| line.contains('@') && !stmt.ask)
            .map(|line| {
                gist::uncounted(
                    &vet::unpicked(&line)
                        .replace("adj pl", "adj")
                        .replace("csc pl", "csc")
                        .replace("adj csc", "csc"),
                    &["ppl"],
                )
            });
        let line = line.map(|line| {
            // "Exactly one swimmer" keeps its noun only as a count's.
            let line = re!(r"(\d) ppl")
                .replace_all(&line, "$1")
                .replace("pl adj", "adj");
            // "Right after Bo or right before Bo": next to Bo either way.
            re!(r"adj (ahd|bhd) @(\d) or adj (ahd|bhd) @(\d)$")
                .replace(&line, |c: &regex::Captures| {
                    let part = |i: usize| c.get(i).map_or("", |m| m.as_str());
                    if part(1) != part(3) && part(2) == part(4) {
                        format!("csc @{}", part(2))
                    } else {
                        part(0).to_string()
                    }
                })
                .into_owned()
        });
        let line = line.map(|line| gist::echoed(line.trim_matches([' ', ',', ':', '-'])));
        if let Some(clue) = line.and_then(|line| text::compound(&line, None, 4, &read)) {
            clues.push(clue);
        } else if asking {
            asks.push(stmt);
        } else {
            setting.admits(&reader(&CLUES), stmts, stmt, false)?;
        }
    }
    if clues.is_empty() {
        return None;
    }
    let request = gist::request(&reader(&ASKS), stmts, &asks)?;
    let tokens: Vec<&str> = request.split(' ').filter(|t| !t.is_empty()).collect();
    let name = |at: usize| names.get(at).map(String::as_str);
    let people: Vec<usize> = tokens
        .iter()
        .filter_map(|t| t.strip_prefix('@').and_then(text::digit))
        .collect();
    if [
        "not", "neither", "ahd", "bhd", "btw", "csc", "keys", "alpha",
    ]
    .iter()
    .any(|t| tokens.contains(t))
    {
        return None;
    }
    // The places the request names, in the order it names them.
    let mut marks: Vec<usize> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let ranked = at.checked_sub(1).and_then(|i| tokens.get(i)) == Some(&"pl");
        if let Some(set) = places(token, n) {
            marks.push(set.trailing_zeros() as usize);
        } else if let Ok(number) = token.parse::<usize>() {
            if ranked && (1..=n).contains(&number) {
                marks.push(number - 1);
            } else if number != n && number != 1 {
                return None;
            }
        }
    }
    match gist::form(&request)? {
        Form::Array if people.is_empty() => {
            // First to last is the order given; anything else is not carried out.
            let ends = marks.iter().all(|m| *m == 0 || *m == n - 1);
            if !ends || !downward(&tokens, n) || gist::has(&request, "top") {
                return None;
            }
            let order = world::decide(n, 1, &clues, |w| {
                (0..n).map(|at| w.holder(0, at)).collect::<Option<Vec<_>>>()
            })?;
            text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
        }
        Form::Name if people.is_empty() => {
            let [place] = marks.as_slice() else {
                return None;
            };
            let who = world::decide(n, 1, &clues, |w| w.holder(0, *place))?;
            name(who).map(str::to_string)
        }
        Form::Digits if marks.is_empty() => {
            let [who] = people.as_slice() else {
                return None;
            };
            let place = world::decide(n, 1, &clues, |w| w.value(0, *who))?;
            Some((place + 1).to_string())
        }
        _ => None,
    }
}
