//! The second reading of numbered places in a row: who has which place
//! and which thing, from clues about sides, neighbours and numbers.

use super::gist::{self, Form, Stmt};
use super::text::{self, group, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Clue, Span, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    ("left|leftmost|left-hand", "dL"),
    ("right|rightmost|right-hand", "dR"),
    ("west|western|westernmost", "dW"),
    ("east|eastern|easternmost", "dE"),
    ("north|northern|northernmost", "dN"),
    ("south|southern|southernmost", "dS"),
    // "A rake has been left on each plot" is no side.
    ("been left on|been left in|was left on|was left in|were left on|were left in", ""),
    ("higher|greater|larger|bigger|more|later|above", "hi"),
    ("lower|smaller|less|earlier|below", "lo"),
    (
        "immediately|directly|just|straight|the very next|very next|next|right next|immediate",
        "adj",
    ),
    (
        "next to|beside|adjacent to|adjacent|alongside|neighbouring|neighboring|next door to|right next door to|immediately next to|next door|right beside|right beside|right next to|directly next to|directly beside|neighbours|neighbors|neighbour|neighbor|side by side|right by|borders|bordering",
        "beside",
    ),
    (
        "locker|lockers|stall|stalls|bench|benches|house|houses|room|rooms|seat|seats|booth|booths|cubby|cubbies|pitch|pitches|shed|sheds|desk|desks|box|boxes|slot|slots|cabin|cabins|tent|tents|plot|plots|bay|bays|berth|berths|hut|huts|shop|shops|chair|chairs|cell|cells|space|spaces|spot|spots|position|positions|place|places|peg|pegs|hook|hooks|stool|stools|shelf|shelves|drawer|drawers|garage|garages|stable|stables|cage|cages|tank|tanks|bed|beds|lane|lanes|cottage|cottages|office|offices|unit|units|stand|stands|door|doors|pigeonhole|pigeonholes|kennel|kennels|table|tables|compartment|compartments",
        "seat",
    ),
    ("number|numbers|numbered|labelled|labeled", "num"),
    (
        "end|ends|either end|one end|an end|the end|one of the ends|one of the two ends|at one end|at an end|at either end",
        "end",
    ),
    ("middle|centre|center", "mid"),
    ("even|even-numbered", "even"),
    ("odd|odd-numbered", "odd"),
    (
        "sum|add up to|adds up to|sum to|sums to|total|totals|come to|comes to|added together|add to|if you add|if we add|if i add|adding|add|added to|plus",
        "sum",
    ),
    (
        "between|in between|separate|separates|separating|separated|sandwiched between",
        "btw",
    ),
    ("them|they|the two|each other|one another|those two", "them"),
    ("her|his|their|whose|its", "own"),
    (
        "the one with|one with|the one that has|the one holding|the one containing|the one where|the one|same for|the same for|the same goes for|likewise for|the same is true of|as for",
        "",
    ),
    ("one of", "oneof"),
    ("last|final", "last"),
    ("both", "both"),
    ("not|never", "not"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or", "or"),
    ("either", "either"),
    ("and|but|while|whereas|and also|though|although", "&"),
    ("exactly|precisely", "="),
    ("at least|no fewer than", ">="),
    ("at most|no more than", "<="),
    (
        "is|are|was|were|has|have|had|holds|hold|contains|contain|sells|sell|sold|stored|stores|stands|stand|stood|standing|grew|grows|kept|keeps|keep|sits|sit|lies|lie|in|at|on|of|the|a|an|to|by|than|which|that|there|also|so|it|does|do|did|side|somewhere|anywhere|from|with|gives|give|equals|makes|make|you get|we get|i get|uses|use|used|runs|run|works|work|owns|own|occupies|occupy|belongs|belong|goes|go|found|located|placed|put|set|row|line|corridor|street|road|hall|hallway|avenue|terrace|quay|passage|then|too|as|you|get",
        "",
    ),
];

static CLUES: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[gist::ASKER, WORDS]));
static ASKS: LazyLock<Lexicon> = LazyLock::new(|| {
    Lexicon::new(&[
        gist::ASKER,
        gist::REQUEST,
        &[
            ("to|through|down to|up to", "upto"),
            ("from", "from"),
            ("first", "o1"),
        ],
        WORDS,
    ])
});

/// Whoever a clue speaks of: a person, or whoever has a thing.
type Carry = (Who, Who);

fn beside(a: Who, b: Who) -> Clue {
    Clue::Gap {
        a,
        b,
        lo: 1,
        hi: 1,
        span: Span::Apart,
    }
}

struct Row {
    n: usize,
    /// The symbols for the low-numbered and high-numbered sides, when the prompt says them.
    sides: Option<(String, String)>,
}

fn who(token: &str) -> Option<Who> {
    match token.split_at_checked(1)? {
        ("@", digit) => text::digit(digit).map(Who::Person),
        ("%", digit) => text::digit(digit).map(|v| Who::Holder(1, v)),
        _ => None,
    }
}

impl Row {
    fn range(&self, how: &str, k: usize) -> Option<(i32, i32)> {
        let k = i32::try_from(k).ok()?;
        let top = i32::try_from(self.n).ok()? - 1;
        Some(match how {
            ">=" => (k + 1, top),
            "<=" => (1, k + 1),
            _ => (k + 1, k + 1),
        })
        .filter(|(lo, hi)| lo <= hi && *hi <= top)
    }

    fn clause(&self, said: &str, carry: Option<Carry>) -> Option<(Clue, Option<Carry>)> {
        let n = self.n;
        // The sides of the row become "lo" and "hi" where the prompt fixed them.
        let mut sided = Vec::new();
        for token in said.split(' ') {
            sided.push(match (&self.sides, token) {
                (Some((low, _)), t) if t == low => "lo",
                (Some((_, high)), t) if t == high => "hi",
                (_, t) if t.len() == 2 && t.starts_with('d') => return None,
                (_, t) => t,
            });
        }
        let said = sided.join(" ");
        let said = said.strip_prefix("own ").unwrap_or(&said);
        let entity = |token: &str| token.starts_with('@') || token.starts_with('%');
        // "To the left of the vase, though not right beside it."
        if let (Some((a, b)), true) = (
            carry,
            re!(r"^(?:them )?not (?:adj )?beside(?: them)?$").is_match(said),
        ) {
            return (a != b).then_some((beside(a, b).not(), carry));
        }
        let said = match carry {
            Some((subject, _))
                if !said.split(' ').next().is_some_and(entity) && !said.contains("them") =>
            {
                let first = said.split(' ').next().unwrap_or("");
                let leads = [
                    "not", "neither", "adj", "lo", "hi", "beside", "end", "even", "odd", "seat",
                    "mid", "last",
                ];
                let counted = first.parse::<usize>().is_ok() && !said.contains("btw");
                let token = match subject {
                    Who::Person(p) => format!("@{p}"),
                    Who::Holder(_, v) => format!("%{v}"),
                };
                if leads.contains(&first) || counted || first.starts_with('o') || first == "=" {
                    format!("{token} {said}")
                } else {
                    said.to_string()
                }
            }
            _ => said.to_string(),
        };
        let said = said.as_str();
        let at = |caps: &regex::Captures, i: usize| who(group(caps, i));
        let place = |k: &str| {
            text::count(k)
                .filter(|k| (1..=n).contains(k))
                .map(|k| 1u32 << (k - 1))
        };
        let keep = |a: Who, b: Who| Some((a, b));
        if let Some(caps) =
            re!(r"^([@%]\d) (not )?seat (\d)(?: or (?:seat )?(\d))?$").captures(said)
        {
            let me = at(&caps, 1)?;
            let mut set = place(group(&caps, 3))?;
            if let Some(other) = caps.get(4) {
                set |= place(other.as_str())?;
            }
            return Some((Clue::At(me, set).when(caps.get(2).is_some()), keep(me, me)));
        }
        if let Some(caps) = re!(r"^seat (\d) (not )?([@%]\d)$").captures(said) {
            let me = at(&caps, 3)?;
            return Some((
                Clue::At(me, place(group(&caps, 1))?).when(caps.get(2).is_some()),
                keep(me, me),
            ));
        }
        if let Some(caps) = re!(r"^([@%]\d) neither seat (\d) nor (?:seat )?(\d)$").captures(said) {
            let me = at(&caps, 1)?;
            let set = place(group(&caps, 2))? | place(group(&caps, 3))?;
            return Some((Clue::At(me, set).not(), keep(me, me)));
        }
        if let Some(caps) = re!(r"^([@%]\d) (not )?(end|mid|even|odd|last|o\d)$").captures(said) {
            let me = at(&caps, 1)?;
            let all = (1u32 << n) - 1;
            let evens = (0..n)
                .filter(|i| i % 2 == 1)
                .fold(0u32, |set, i| set | 1 << i);
            let set = match group(&caps, 3) {
                "end" => 1 | 1 << (n - 1),
                "mid" if n % 2 == 1 => 1 << (n / 2),
                "even" => evens,
                "odd" => all & !evens,
                "last" => 1 << (n - 1),
                ordinal => place(ordinal.strip_prefix('o')?)?,
            };
            return Some((Clue::At(me, set).when(caps.get(2).is_some()), keep(me, me)));
        }
        if let Some(caps) = re!(r"^([@%]\d) (not )?(adj )?(lo|hi) ([@%]\d)$").captures(said) {
            let (me, other) = (at(&caps, 1)?, at(&caps, 5)?);
            let (low, high) = if group(&caps, 4) == "lo" {
                (me, other)
            } else {
                (other, me)
            };
            let clue = match caps.get(3) {
                Some(_) => Clue::after(high, low, 1),
                None => Clue::later(high, low),
            };
            return (me != other).then_some((clue.when(caps.get(2).is_some()), keep(me, other)));
        }
        if let Some(caps) = re!(r"^([@%]\d) (?:= )?(\d) (?:seat )?(lo|hi) ([@%]\d)$").captures(said)
        {
            let (me, other) = (at(&caps, 1)?, at(&caps, 4)?);
            let steps = text::count(group(&caps, 2)).filter(|k| (1..n).contains(k))?;
            let (low, high) = if group(&caps, 3) == "lo" {
                (me, other)
            } else {
                (other, me)
            };
            let clue = Clue::after(high, low, i32::try_from(steps).ok()?);
            return (me != other).then_some((clue, keep(me, other)));
        }
        if let Some(caps) = re!(r"^([@%]\d) (not )?(?:adj )?beside ([@%]\d)$")
            .captures(said)
            .or_else(|| {
                re!(r"^([@%]\d) (?:& |, )([@%]\d) (not )?(?:adj )?beside(?: them)?$").captures(said)
            })
        {
            let refs: Vec<Who> = caps
                .iter()
                .skip(1)
                .flatten()
                .filter_map(|m| who(m.as_str()))
                .collect();
            let [a, b] = refs.as_slice() else {
                return None;
            };
            return (a != b).then_some((beside(*a, *b).when(gist::has(said, "not")), keep(*a, *b)));
        }
        let between = [
            re!(r"^(?:(=|>=|<=) )?(\d) (?:seat )?btw ([@%]\d) (?:& )?([@%]\d)$"),
            re!(r"^btw ([@%]\d) & ([@%]\d) (?:(=|>=|<=) )?(\d)(?: seat)?$"),
            re!(r"^([@%]\d) & ([@%]\d) btw (?:(=|>=|<=) )?(\d)(?: seat)?$"),
            re!(r"^([@%]\d) & ([@%]\d) (?:(=|>=|<=) )?(\d) (?:seat )?btw(?: them)?$"),
        ];
        for (index, pattern) in between.iter().enumerate() {
            if let Some(caps) = pattern.captures(said) {
                let (how, count, a, b) = if index == 0 {
                    (1, 2, 3, 4)
                } else {
                    (3, 4, 1, 2)
                };
                let (a, b) = (at(&caps, a)?, at(&caps, b)?);
                let (lo, hi) = self.range(group(&caps, how), text::count(group(&caps, count))?)?;
                let gap = Clue::Gap {
                    a,
                    b,
                    lo,
                    hi,
                    span: Span::Apart,
                };
                return (a != b).then_some((gap, keep(a, b)));
            }
        }
        if let Some(caps) = re!(r"^(?:(=|>=|<=) )?(\d) (?:seat )?btw(?: them)?$").captures(said) {
            let (a, b) = carry?;
            let (lo, hi) = self.range(group(&caps, 1), text::count(group(&caps, 2))?)?;
            let gap = Clue::Gap {
                a,
                b,
                lo,
                hi,
                span: Span::Apart,
            };
            return (a != b).then_some((gap, carry));
        }
        if let Some(caps) = re!(r"^([@%]\d) & ([@%]\d) sum (\d\d?)$")
            .captures(said)
            .or_else(|| re!(r"^sum ([@%]\d) (?:& )?([@%]\d) (?:& )?(\d\d?)$").captures(said))
            .or_else(|| re!(r"^([@%]\d) sum ([@%]\d) (?:seat |num )*(\d\d?)$").captures(said))
        {
            let (a, b) = (at(&caps, 1)?, at(&caps, 2)?);
            let total = i32::try_from(text::count(group(&caps, 3))?).ok()?;
            let sum = Clue::Sum {
                a,
                b,
                ka: 1,
                kb: 1,
                lo: total,
                hi: total,
            };
            return (a != b).then_some((sum, keep(a, b)));
        }
        if let Some(caps) = re!(r"^them (not )?(?:adj )?beside(?: them)?$").captures(said) {
            let (a, b) = carry?;
            return (a != b).then_some((beside(a, b).when(caps.get(1).is_some()), carry));
        }
        // Who has what: a person and things, with nothing about places.
        if let Some(caps) =
            re!(r"^@(\d) (not |neither |not either )?(%\d(?: (?:, |or |nor |, or |, nor |& not |, not )%\d)*)$").captures(said)
        {
            let me = Who::Person(text::digit(group(&caps, 1))?);
            let things: Vec<usize> = group(&caps, 3)
                .split(' ')
                .filter_map(|t| t.strip_prefix('%').and_then(text::digit))
                .collect();
            let denied = caps.get(2).is_some();
            let clue = match (denied, things.as_slice()) {
                (_, [thing]) => Clue::Has(me, 1, *thing).when(denied),
                (true, many) => Clue::All(many.iter().map(|t| Clue::Has(me, 1, *t).not()).collect()),
                _ => return None,
            };
            return Some((clue, keep(me, me)));
        }
        if let Some(caps) = re!(r"^%(\d) (not )?@(\d)$").captures(said) {
            let me = Who::Person(text::digit(group(&caps, 3))?);
            let clue = Clue::Has(me, 1, text::digit(group(&caps, 1))?);
            return Some((clue.when(caps.get(2).is_some()), keep(me, me)));
        }
        None
    }
}

// The far side from the one the numbering starts at.
fn across(side: &str) -> Option<&'static str> {
    Some(match side {
        "dL" => "dR",
        "dR" => "dL",
        "dW" => "dE",
        "dE" => "dW",
        "dN" => "dS",
        "dS" => "dN",
        _ => return None,
    })
}

/// Who has which numbered place in a row.
pub(super) fn row(stmts: &[Stmt], names: &[String]) -> Option<String> {
    let n = names.len();
    if !(3..=8).contains(&n) || stmts.iter().any(|stmt| stmt.quote.is_some()) {
        return None;
    }
    // The things in the places: the one list of as many plain words as there are people.
    let mut things: Option<Vec<String>> = None;
    for stmt in stmts {
        for (_, _, list) in gist::lists(&stmt.words, n) {
            let plain = list
                .iter()
                .all(|w| w.bytes().all(|b| b.is_ascii_lowercase()));
            if plain && !list.iter().any(|w| CLUES.knows(w)) && things.replace(list).is_some() {
                return None;
            }
        }
    }
    let values = vec![Vec::new(), things?];
    // The noun for a place: the word in front of a place's number.
    let mut nouns = gist::group_nouns(stmts, n, &CLUES);
    for stmt in stmts {
        for pair in stmt.words.windows(2) {
            if let [noun, number] = pair {
                let lower = noun.to_ascii_lowercase();
                let plain = lower.len() > 2 && lower.bytes().all(|b| b.is_ascii_lowercase());
                if number.parse::<usize>().is_ok()
                    && plain
                    && !CLUES.knows(&lower)
                    && !gist::risky(&lower)
                {
                    nouns.push(lower);
                }
            }
        }
    }
    let nouns = gist::noun_forms(&nouns, "seat");
    let reader = |lexicon| Reader {
        people: names,
        values: &values,
        extra: &nouns,
        lexicon,
    };
    let bare = Reader {
        people: names,
        values: &[],
        extra: &nouns,
        lexicon: &CLUES,
    };
    // Entities by one sign each, and the nouns around them dropped:
    // "Cleo's locker", "the locker holding the lantern", "locker number 3".
    let tidy = |line: &str| {
        let line = line.replace("#1.", "%");
        // "The very next one to the east": the "one" is the place, not a count.
        let line = re!(r"adj 1 (d[LRWENS]|lo|hi)").replace_all(&line, "adj $1");
        let tokens: Vec<&str> = line
            .split(' ')
            .filter(|t| !["'s", "num", ":"].contains(t))
            .collect();
        let mut out: Vec<&str> = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            let number = |i: Option<usize>| {
                i.and_then(|i| tokens.get(i))
                    .is_some_and(|t| t.parse::<usize>().is_ok())
            };
            if *token != "seat" || number(Some(at + 1)) || number(at.checked_sub(1)) {
                out.push(token);
            }
        }
        out.join(" ")
    };
    // The statement that numbers the places says which side is the low one.
    let mut sides = None;
    let mut numbered = false;
    for stmt in stmts {
        let Some(read) = gist::read(&reader(&CLUES), &stmt.words) else {
            continue;
        };
        let tokens: Vec<&str> = read.line.split(' ').collect();
        // "They go 1, 2, 3, 4 from left to right" says it without the word.
        let spelt = tokens
            .iter()
            .filter_map(|t| t.parse::<usize>().ok())
            .eq(1..=n)
            && tokens
                .iter()
                .filter(|t| t.len() == 2 && t.starts_with('d'))
                .count()
                == 2;
        let start = tokens
            .iter()
            .position(|t| *t == "num")
            .or_else(|| tokens.iter().position(|t| *t == "1").filter(|_| spelt));
        let Some(from) = start else {
            continue;
        };
        // What follows "numbered", up to the first person or thing.
        let after: Vec<&str> = tokens
            .iter()
            .skip(from)
            .copied()
            .take_while(|t| !t.starts_with('@') && !t.starts_with('#'))
            .collect();
        // Nothing past the comma after the numbers and their direction tells of the numbering.
        let way = after
            .iter()
            .rposition(|t| t.len() == 2 && t.starts_with('d'));
        let end = way.and_then(|way| {
            after
                .iter()
                .skip(way)
                .position(|t| *t == ",")
                .map(|k| way + k)
        });
        let after = after.get(..end.unwrap_or(after.len()))?;
        let numbers: Vec<usize> = after.iter().filter_map(|t| t.parse().ok()).collect();
        let ways: Vec<&str> = after
            .iter()
            .copied()
            .filter(|t| t.len() == 2 && t.starts_with('d'))
            .collect();
        let span = matches!(numbers.as_slice(), [1, top, rest @ ..] if *top == n && rest.iter().all(|k| *k == 1));
        // "Numbers 1, 2, 3 and 4" spelt out one by one.
        if !span && !numbers.iter().copied().eq(1..=n) {
            continue;
        }
        if numbered {
            return None;
        }
        numbered = true;
        sides = match ways.as_slice() {
            [low, high] if across(low) == Some(high) => Some((low.to_string(), high.to_string())),
            // "1 to 5 from the left" starts there; "1 to 5 going right" ends there.
            [side] => {
                let lower: Vec<String> =
                    stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
                let at = lower.iter().position(|w| {
                    !w.is_empty() && reader(&CLUES).read(std::slice::from_ref(w)) == **side
                })?;
                let lead = lower.get(at.saturating_sub(3)..at)?;
                let toward = |w: &String| {
                    ["to", "towards", "toward", "going", "moving", "running"].contains(&w.as_str())
                };
                let from = |w: &String| {
                    ["from", "starting", "beginning", "counting"].contains(&w.as_str())
                };
                let far = across(side)?;
                // "5 on the right" puts the last number there.
                let starts = match lead.iter().rev().find(|w| toward(w) || from(w)) {
                    Some(word) => from(word),
                    None => {
                        let k = lower
                            .get(..at)?
                            .iter()
                            .rev()
                            .take(4)
                            .find_map(|w| text::count(w))?;
                        if k != 1 && k != n {
                            return None;
                        }
                        k == 1
                    }
                };
                let (low, high) = if starts { (*side, far) } else { (far, *side) };
                Some((low.to_string(), high.to_string()))
            }
            [] => None,
            _ => return None,
        };
    }
    if !numbered {
        return None;
    }
    let row = Row { n, sides };
    let read = |said: &str, carry: Option<Carry>| row.clause(said, carry);
    let mut clues = Vec::new();
    let setting = gist::Scene {
        n,
        allowed: &[
            "seat", "num", "dL", "dR", "dW", "dE", "dN", "dS", "own", "them", "end", "beside",
            "oneof",
        ],
        numbers: &[],
        story: false,
        deed: false,
    };
    let mut asks: Vec<&Stmt> = Vec::new();
    for stmt in stmts {
        // "If you add up A's and B's numbers you get 6."
        let summed = re!(
            r"^(?i:if (?:you|we|i) add (?:up |together )?)(.+?)(?: together| up)?(?: ,)? (?:you|we|i|the (?:total|result|answer) is|it) ?(?:get|gets|have|reach|makes?)? (\w+)$"
        );
        let words: Vec<String> = summed
            .replace(&stmt.words.join(" "), |c: &regex::Captures| {
                let part = |i: usize| c.get(i).map_or("", |m| m.as_str());
                if part(1).contains(" and ") {
                    format!("{} add up to {}", part(1), part(2))
                } else {
                    part(0).to_string()
                }
            })
            .replace(" number makes ", " number is ")
            .split(' ')
            .map(str::to_string)
            .collect();
        let line = gist::careful(&reader(&CLUES), &words)
            .filter(|line| (line.contains('@') || line.contains('#')) && !stmt.ask)
            .filter(|_| !vet::sidelong(&words))
            .map(|line| tidy(&vet::unpicked(&line)));
        let line = line.map(|line| gist::echoed(line.trim_matches([' ', ',', ':', '-'])));
        let clue = line.as_deref().and_then(|line| compound(line, &read));
        if let Some(clue) = clue {
            clues.push(clue);
            continue;
        }
        // Outside the clues the things appear all together or not at all.
        let full = gist::read(&reader(&CLUES), &stmt.words)?;
        let held = full.line.split(' ').filter(|t| t.starts_with('#')).count();
        if held != 0 && held != n {
            return None;
        }
        if gist::requests(stmt) {
            asks.push(stmt);
        } else if vet::lavish(&stmt.words, n) {
            return None;
        } else {
            let counted: Vec<usize> = (1..=n).collect();
            let spelt = full
                .line
                .split(' ')
                .filter_map(|t| t.parse::<usize>().ok())
                .eq(1..=n);
            let numbers = if spelt || full.line.split(' ').any(|t| t == "num") {
                counted.as_slice()
            } else {
                &[]
            };
            // "The door is at the right-hand end" could be a clue; only the
            // statement that numbers the row may speak of its sides.
            let side = |t: &str| {
                t.len() == 2 && t.starts_with('d')
                    || ["end", "lo", "hi", "last", "mid"].contains(&t)
            };
            if numbers.is_empty() && full.line.split(' ').any(side) {
                return None;
            }
            let setting = gist::Scene { numbers, ..setting };
            setting.admits(&bare, stmts, stmt, held == n)?;
        }
    }
    if clues.is_empty() {
        return None;
    }
    let request = gist::request(&reader(&ASKS), stmts, &asks)?;
    let request = tidy(&request);
    let tokens: Vec<&str> = request.split(' ').filter(|t| !t.is_empty()).collect();
    let unfit = [
        "not", "neither", "beside", "btw", "keys", "alpha", "sum", "even", "odd", "end", "hi",
    ];
    if unfit.iter().any(|t| tokens.contains(t)) || tokens.iter().any(|t| t.starts_with('%')) {
        return None;
    }
    // Places named in the request run from 1 up, and sides from the low one.
    let numbers: Vec<usize> = tokens.iter().filter_map(|t| t.parse().ok()).collect();
    let mut rest: &[usize] = &numbers;
    while let [first, tail @ ..] = rest {
        if *first == n && tail.first() != Some(&n) && !tail.is_empty() {
            rest = tail;
        } else {
            break;
        }
    }
    let ways: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| t.len() == 2 && t.starts_with('d'))
        .collect();
    let sided = match (&row.sides, ways.as_slice()) {
        (_, []) => true,
        (Some((low, high)), [a, b]) => a == low && b == high,
        (Some((low, _)), [a]) => a == low,
        _ => false,
    };
    let people: Vec<usize> = tokens
        .iter()
        .filter_map(|t| t.strip_prefix('@').and_then(text::digit))
        .collect();
    let name = |at: usize| names.get(at).map(String::as_str);
    // "First" and "last" must stand the usual way round, and a lone
    // number must count the names rather than name a place to start at.
    let spot = |mark: &str| tokens.iter().position(|t| *t == mark);
    let before = |at: usize| at.checked_sub(1).and_then(|i| tokens.get(i)).copied();
    let after = |at: usize| tokens.get(at + 1).copied();
    let ended = match (spot("o1"), spot("last")) {
        (_, None) => true,
        (Some(first), Some(last)) => first < last,
        (None, Some(last)) => before(last).and_then(|t| t.parse::<usize>().ok()) == Some(n),
    };
    let started = spot("o1").is_none_or(|at| {
        before(at)
            .and_then(|t| t.parse::<usize>().ok())
            .is_none_or(|k| k == 1)
    });
    let counted = match rest {
        [only] if *only == n => tokens
            .iter()
            .position(|t| t.parse::<usize>().ok() == Some(n))
            .is_some_and(|at| {
                before(at) != Some("seat") && matches!(after(at), Some("names" | "seat"))
            }),
        [] | [1] => true,
        all if all.iter().copied().eq(1..=n) => true,
        [1, last] => *last == n,
        // "From stall 1 to stall 5 ... the five names."
        [1, last, count] => *last == n && *count == n && gist::has(&request, "names"),
        _ => false,
    };
    match gist::form(&request)? {
        Form::Array if people.is_empty() && sided && ended && started && counted => {
            let order = world::decide(n, 2, &clues, |w| {
                (0..n).map(|at| w.holder(0, at)).collect::<Option<Vec<_>>>()
            })?;
            text::json_array(&order.iter().map(|p| name(*p)).collect::<Option<Vec<_>>>()?)
        }
        _ => None,
    }
}

// Clauses joined by "and" or commas, the subject carried from one to the next.
type Clause<'a> = &'a dyn Fn(&str, Option<Carry>) -> Option<(Clue, Option<Carry>)>;

fn compound(line: &str, read: Clause) -> Option<Clue> {
    text::compound(line, None, 4, read)
}
