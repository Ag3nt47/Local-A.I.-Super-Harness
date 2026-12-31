//! The second reading of logic grids. Nobody shares a value, so a clue
//! only says that one person or holder is, or is not, another; the
//! reading looks for who is named and how the naming is joined or denied.

use super::gist::{self, Form, Stmt};
use super::grid;
use super::text::{self, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Clue, Who};
use std::sync::LazyLock;

const WORDS: Table = &[
    // Of food, not of a list.
    ("they ordered|each ordered|ordered by|person ordered|who ordered|was ordered|had ordered|have ordered", "v"),
    (
        "one|person|people|someone|somebody|owner|holder|user|fan|lover|rider|driver|taker|commuter|traveller|passenger|drinker|player|eater|wearer|keeper|reader|buyer|maker|grower|member|whoever|visitor|guest|attendee|caller|customer|shopper|volunteer|artist|author|writer|whose|who|individual",
        "one",
    ),
    ("not|never|no", "not"),
    ("none of|none", "none"),
    ("neither", "neither"),
    ("nor", "nor"),
    ("or", "or"),
    ("either", "either"),
    ("both", "both"),
    ("and|but|while|whereas|and also", "&"),
    ("each|every|all|everyone|everybody|each of", "each"),
    ("same|identical", "same"),
    ("different|distinct|unique|differently|differ|differs", "diff"),
    ("that", "that"),
    (
        "only|just|exactly|precisely|again|own|respective|the|a|an|this|these|those|some|of|in|on|at|to|for|by|as|from|out of|among|amongst|into|here|there|being|is|are|was|were|be|been|does|do|did|has been|have been|also|too|it|its|'s|turns out|happens",
        "",
    ),
];

static CLUES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::ASKER, grid::LOOSE, WORDS, grid::LINKS]));
static ASKS: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[gist::ASKER, WORDS, gist::REQUEST, grid::LOOSE, grid::LINKS]));

// Words of a setting that carry no risk when a clue repeats them.
const USUAL: &str =
    "move moves moved moving always day days week weeks month months year years time";

// Verbs of having that fit any category and so name none.
const GENERIC: &str = "write writes writing wrote written about have has had having get gets got getting take takes took taken taking make \
    makes made making keep keeps kept keeping go goes went going come comes came coming use uses \
    used using hold holds held holding give gives gave given bring brings brought belong belongs \
    belonged own owns owned like likes liked love loves loved prefer prefers preferred choose \
    chooses chose chosen pick picks picked select selects selected favour favours favor favors";

fn among(list: &'static str, word: &str) -> bool {
    crate::harness::wordlist::has(list, word)
}

/// Somebody a clue names: a person, or whoever has a value.
#[derive(Clone, Copy, PartialEq)]
enum Named {
    Person(usize),
    Value(usize, usize),
}

impl Named {
    fn read(token: &str) -> Option<Named> {
        let (sign, rest) = token.split_at_checked(1)?;
        match sign {
            "@" => text::digit(rest).map(Named::Person),
            "#" | "$" => {
                let (cat, value) = rest.split_once('.')?;
                Some(Named::Value(text::digit(cat)?, text::digit(value)?))
            }
            _ => None,
        }
    }

    fn who(self) -> Who {
        match self {
            Named::Person(p) => Who::Person(p),
            Named::Value(c, v) => Who::Holder(c, v),
        }
    }

    // Two people, or two values of one category, cannot be the same one.
    fn apart(self, other: Named) -> bool {
        match (self, other) {
            (Named::Person(_), Named::Person(_)) => false,
            (Named::Value(a, _), Named::Value(b, _)) => a != b,
            _ => true,
        }
    }
}

// The one named by `subject` is, or is not, each of those in `list`;
// with `any`, is one of them.
fn link(subject: Named, list: &[Named], denied: bool, any: bool) -> Option<Clue> {
    let alike = list
        .iter()
        .all(|item| matches!((item, list.first()), (a, Some(b)) if !a.apart(*b) || a == b));
    if list.is_empty() || !alike || !list.iter().all(|item| subject.apart(*item)) {
        return None;
    }
    if !text::distinct(list) {
        return None;
    }
    let same = |item: &Named| Clue::Same(subject.who(), item.who());
    Some(match (list, denied, any) {
        ([only], _, _) => same(only).when(denied),
        (many, true, _) => Clue::All(many.iter().map(|item| same(item).not()).collect()),
        (many, false, true) => Clue::Any(many.iter().map(same).collect()),
        _ => return None,
    })
}

fn clause(said: &str, carry: Option<Named>) -> Option<(Clue, Option<Named>)> {
    let tokens: Vec<&str> = said.split(' ').filter(|t| !t.is_empty()).collect();
    let named = |token: &&str| ["@", "#", "$"].iter().any(|sign| token.starts_with(sign));
    // A clause that opens without anybody goes on about the one before.
    let lead = tokens
        .iter()
        .find(|t| !["v", "w", "'s", ","].contains(t))
        .copied()?;
    let carried = carry.filter(|_| {
        ["not", "neither", "none", "either", "#"]
            .iter()
            .any(|s| lead.starts_with(s))
    });
    let things = tokens.iter().filter(|t| t.starts_with('#')).count();
    let people = tokens
        .iter()
        .filter(|t| t.starts_with('@') || t.starts_with('$'))
        .count();
    let linked = tokens.iter().any(|t| ["v", "w"].contains(t));
    // "A met the tea drinker" names two people and does not say they
    // are one; only "is" can.
    let read = |subject: Option<Named>| {
        let people = people + usize::from(subject.is_some());
        if things == 0 && linked && people > 0 {
            return None;
        }
        let mut shape = String::new();
        let mut all: Vec<Named> = Vec::new();
        if let Some(subject) = subject {
            shape.push_str("E ");
            all.push(subject);
        }
        for token in tokens.iter().filter(|t| !["v", "w", "'s"].contains(t)) {
            if named(token) {
                all.push(Named::read(token)?);
                shape.push_str("E ");
            } else {
                shape.push_str(token);
                shape.push(' ');
            }
        }
        let shape = shape
            .trim_end()
            .strip_suffix(" either")
            .unwrap_or(shape.trim_end());
        let (first, rest) = all.split_first()?;
        let (last, front) = all.split_last()?;
        let clue = if re!(r"^E (not )?E$").is_match(shape) {
            link(*first, rest, shape.contains("not"), false)
        } else if re!(r"^E not (?:either )?E(?: , E)*(?: ,)? (?:or|nor) E$").is_match(shape)
            || re!(r"^E neither E(?: (?:, |nor |, nor )E)*(?: ,)? nor E$").is_match(shape)
            || re!(r"^E none E(?: , E)*(?:(?: ,)? (?:&|or|nor) E)?$").is_match(shape)
        {
            link(*first, rest, true, false)
        } else if re!(r"^E (?:either )?E(?: , E)*(?: ,)? or E$").is_match(shape) {
            link(*first, rest, false, true)
        } else if re!(r"^neither E nor E E$").is_match(shape) {
            link(*last, front, true, false)
        } else if re!(r"^(?:either )?E or E E$").is_match(shape) {
            link(*last, front, false, true)
        } else {
            None
        };
        clue.map(|clue| (clue, Some(*first)))
    };
    read(None).or_else(|| read(carried))
}

// Whoever a value stands for when a word for a person goes with it:
// "the tea drinker", "the one who grows mint", "the goldfish's owner".
fn settle(line: &str) -> Option<String> {
    let after = re!(r"#(\d\.\d)(?: v)?(?: 's)?(?: one\b)+").replace_all(line, "$$$1");
    let told = re!(r"\b(?:one )+(?:(?:v|w) )*#(\d\.\d)").replace_all(&after, "$$$1");
    (!gist::has(&told, "one")).then(|| told.into_owned())
}

// Every form a word of the setting may take in a clue.
fn forms(word: &str) -> Vec<String> {
    let mut out = text::forms(word);
    out.push(word.to_string());
    if let Some(stem) = word.strip_suffix("ies") {
        out.push(format!("{stem}y"));
    } else if let Some(stem) = word.strip_suffix('y') {
        out.push(format!("{stem}ies"));
    }
    out
}

// Whether a sentence sets one list against another, which pairs what stands
// in them: "harp, oboe and cello go with mint, black and green". Lists
// that only name the things have words such as "each" with them, or a
// break or a name of their own in front.
fn paired(line: &str, words: &[String]) -> bool {
    let has = |list: &'static str| words.iter().any(|w| among(list, &w.to_ascii_lowercase()));
    let mut last: Option<&str> = None;
    let mut broken = false;
    let mut touching = false;
    for token in line.split(' ') {
        let sort = match token.split_once('.') {
            Some((cat, _)) if cat.starts_with('#') => Some(cat),
            _ if token.starts_with('@') => Some("@"),
            _ => None,
        };
        match sort {
            Some(sort) => {
                touching |= !broken && last.is_some_and(|before| before != sort);
                (last, broken) = (Some(sort), false);
            }
            None => broken |= [",", ";", ":", "&", "or", "-", "(", ")"].contains(&token),
        }
    }
    let shares = has("each every everyone everybody all different distinct one own between some");
    touching && !shares
        || has("respectively correspond corresponds corresponding matching paired")
            && last.is_some()
}

/// Which value of one category each person has.
pub(super) fn grid(stmts: &[Stmt], names: &[String]) -> Option<String> {
    if stmts.iter().any(|stmt| stmt.quote.is_some()) {
        return None;
    }
    // The people are the first list in the prompt, all of them names.
    let mut people: Option<Vec<String>> = None;
    'find: for stmt in stmts {
        for n in (2..=8).rev() {
            if let Some((_, _, list)) = gist::lists(&stmt.words, n)
                .into_iter()
                .find(|(_, _, list)| list.iter().all(|w| names.contains(w)))
            {
                people = Some(list);
                break 'find;
            }
        }
    }
    let people = people.filter(|list| list.iter().all(|p| names.contains(p)))?;
    let n = people.len();
    if !(3..=6).contains(&n) {
        return None;
    }
    // Every other full list is a category of values; a category may be
    // spelt out again later, as in the request.
    let mut cats: Vec<Vec<String>> = Vec::new();
    let mut shown: Vec<Vec<String>> = Vec::new();
    // Where the lists of the setting stand: statement, start, end, category.
    let mut places: Vec<(usize, usize, usize, Option<usize>)> = Vec::new();
    for (at, stmt) in stmts.iter().enumerate() {
        for (start, end, list) in gist::lists(&stmt.words, n) {
            let lower: Vec<String> = list.iter().map(|w| w.to_ascii_lowercase()).collect();
            if list == people {
                places.push((at, start, end, None));
                continue;
            }
            let again = cats
                .iter()
                .position(|cat| lower.iter().all(|w| cat.contains(w)));
            let fresh = !lower.iter().any(|w| cats.iter().flatten().any(|v| v == w))
                && !list.iter().any(|w| people.contains(w))
                && !lower.iter().any(|w| CLUES.knows(w));
            match again {
                Some(cat) => places.push((at, start, end, Some(cat))),
                None if fresh && !gist::requests(stmt) => {
                    places.push((at, start, end, Some(cats.len())));
                    cats.push(lower);
                    shown.push(list);
                }
                None => return None,
            }
        }
    }
    // A capitalised word outside the lists is somebody or something unaccounted for.
    let listed = |name: &String| {
        people.contains(name)
            || cats
                .iter()
                .flatten()
                .any(|v| *v == name.to_ascii_lowercase())
    };
    if !(1..=3).contains(&cats.len()) || !names.iter().all(listed) {
        return None;
    }
    let size = cats.len();
    let plain = Reader {
        people: &people,
        values: &cats,
        extra: &[],
        lexicon: &CLUES,
    };
    // The statements that set the scene: no clue and no request. Their
    // words are the puzzle's own vocabulary; a word that stands by one
    // list only is a name for that category.
    // A word no lexicon gives a sense beyond that of a linking verb.
    let free = |word: &str| {
        [&*CLUES, &*ASKS].iter().all(|lexicon| {
            let alone = Reader {
                people: &[],
                values: &[],
                extra: &[],
                lexicon,
            };
            let read = alone.read(&[word.to_string()]);
            read == "v" || read.starts_with('?')
        })
    };
    let mut vocabulary: Vec<String> = Vec::new();
    let mut labels: Vec<(String, usize)> = Vec::new();
    for (at, stmt) in stmts.iter().enumerate() {
        let here: Vec<_> = places.iter().filter(|place| place.0 == at).collect();
        let read = plain.read(&stmt.words);
        let partial = read
            .split(' ')
            .any(|t| t.starts_with('@') || t.starts_with('#'));
        if gist::requests(stmt) || (here.is_empty() && partial) {
            continue;
        }
        for (spot, word) in stmt.words.iter().enumerate() {
            // "Dishes: pie, stew ..." opens with the name of the list.
            let word = &if names.contains(word) {
                word.clone()
            } else {
                word.to_ascii_lowercase()
            };
            let fits = word.len() > 2
                && word.bytes().all(|b| b.is_ascii_lowercase())
                && free(word)
                && (!gist::risky(word) || among(USUAL, word))
                && text::count(word).is_none();
            if !fits || cats.iter().flatten().any(|v| v == word) {
                continue;
            }
            vocabulary.push(word.clone());
            // The list a word belongs to: the one it leads up to, or
            // the one before it when a break comes between the word
            // and the next list.
            let next = here
                .iter()
                .filter(|place| place.1 > spot)
                .min_by_key(|place| place.1);
            let before = here
                .iter()
                .filter(|place| place.2 <= spot && place.3.is_some())
                .max_by_key(|place| place.2);
            let breaks = |from: usize, to: usize| {
                stmt.words.get(from..to).is_some_and(|gap| {
                    gap.iter()
                        .any(|w| [",", "and", ";", "but"].contains(&w.as_str()))
                })
            };
            let owner = match (before, next) {
                (Some(place), Some(ahead)) if breaks(spot, ahead.1) => place.3,
                (_, Some(ahead)) => ahead.3,
                (Some(place), None) => place.3,
                _ => None,
            };
            if let Some(cat) = owner.filter(|_| !among(GENERIC, word)) {
                labels.push((word.clone(), cat));
            }
        }
    }
    let mut extra: Vec<(String, String)> = grid::aliases(&cats);
    // What the people are called: a noun counted with their number
    // that is not the name of a category.
    let mut nouns: Vec<String> = Vec::new();
    for stmt in stmts {
        for pair in stmt.words.windows(2) {
            if let [size, noun] = pair {
                let plain = noun.len() > 2 && noun.bytes().all(|b| b.is_ascii_lowercase());
                let label = labels
                    .iter()
                    .any(|(label, _)| forms(label).iter().any(|f| forms(noun).contains(f)));
                let counted = text::count(&size.to_ascii_lowercase()) == Some(n);
                let calm = !gist::risky(noun) || among("neighbours neighbors", noun);
                if counted && plain && !label && free(noun) && calm {
                    nouns.push(noun.clone());
                }
            }
        }
    }
    nouns.extend(
        gist::called(stmts, &people)
            .into_iter()
            .filter(|noun| free(noun)),
    );
    extra.extend(gist::noun_forms(&nouns, "one"));
    // "Rows" and "fences" for rowing and fencing.
    for (c, list) in cats.iter().enumerate() {
        for (v, value) in list.iter().enumerate() {
            let Some(stem) = value.strip_suffix("ing").filter(|stem| stem.len() >= 3) else {
                continue;
            };
            for end in ["", "s", "e", "es", "ed"] {
                let form = format!("{stem}{end}");
                let taken = cats.iter().flatten().any(|other| *other == form)
                    || extra.iter().any(|(known, _)| *known == form);
                if free(&form) && !taken {
                    extra.push((form, format!("#{c}.{v}")));
                }
            }
        }
    }
    for word in &vocabulary {
        let mut owners = labels
            .iter()
            .filter(|(label, _)| forms(label).iter().any(|f| forms(word).contains(f)));
        let first = owners.next().map(|(_, cat)| *cat);
        let mark = match first {
            Some(cat) if owners.all(|(_, other)| *other == cat) => format!("~{cat}"),
            _ => "v".to_string(),
        };
        for form in forms(word) {
            if !free(&form) || extra.iter().any(|(known, _)| *known == form) {
                continue;
            }
            extra.extend(
                ["er", "r", "ers", "rs"].map(|end| (format!("{form}{end}"), "one".to_string())),
            );
            extra.push((form, mark.clone()));
        }
    }
    let reader = |lexicon| Reader {
        people: &people,
        values: &cats,
        extra: &extra,
        lexicon,
    };
    let bare = Reader {
        people: &people,
        values: &[],
        extra: &[],
        lexicon: &CLUES,
    };
    let mut clues = Vec::new();
    let story = gist::Scene {
        n,
        allowed: &[
            "one", "v", "w", "each", "diff", "same", "~0", "~1", "~2", "none",
        ],
        numbers: &[],
        story: true,
        deed: false,
    };
    let mut asks: Vec<&Stmt> = Vec::new();
    for (at, stmt) in stmts.iter().enumerate() {
        let full = reader(&CLUES).read(&gist::bare(&stmt.words));
        let tokens: Vec<&str> = full.split(' ').collect();
        let named = tokens
            .iter()
            .any(|t| t.starts_with('@') || t.starts_with('#'));
        let setting = places.iter().any(|place| place.0 == at);
        let full = re!(r"([@#]\S+|one) :")
            .replace_all(&full, "$1")
            .into_owned();
        let tokens: Vec<&str> = full.split(' ').collect();
        if named && !setting && !stmt.ask {
            // A clue is read whole: nothing in it may go unread, bar a
            // lead-in closed by a colon or a word or two before a comma.
            // "I know that A ...", "Clue: A ...", "Lastly, A ...".
            let first = tokens
                .iter()
                .position(|t| ["@", "#", "one"].iter().any(|s| t.starts_with(s)))?;
            let lead = tokens.get(..first)?;
            let close = lead.iter().rposition(|t| [":", "that", ","].contains(t));
            let mut rest: &[&str] = &tokens;
            if let Some(close) = close {
                let lead = lead.get(..close)?;
                let unsafe_word = |t: &&str| t.strip_prefix('?').is_some_and(gist::risky);
                let turned = lead
                    .iter()
                    .any(|t| ["not", "none", "neither", "or", "either"].contains(t));
                if lead.iter().any(unsafe_word) || turned || lead.len() > 6 {
                    return None;
                }
                rest = tokens.get(close + 1..)?;
            }
            let rest: Vec<&str> = rest.iter().copied().filter(|t| *t != "that").collect();
            let line = rest.join(" ").replace('~', "v~");
            let line = re!(r"v~\d").replace_all(&line, "v");
            let clue = (!line.contains('?') && !line.contains('!'))
                .then(|| settle(&line))
                .flatten()
                .and_then(|line| {
                    text::compound(line.trim_matches([' ', ',', ':', '-']), None, 4, &clause)
                });
            if let Some(clue) = clue {
                clues.push(clue);
                continue;
            }
            if !gist::requests(stmt) {
                return None;
            }
        }
        // Outside the clues, people and values come all together or not at all.
        let count = |sign: &str| tokens.iter().filter(|t| t.starts_with(sign)).count();
        let whole = (0..size).all(|cat| [0, n].contains(&count(&format!("#{cat}."))));
        if !whole || ![0, n].contains(&count("@")) {
            return None;
        }
        if gist::requests(stmt) {
            asks.push(stmt);
        } else if vet::lavish(&stmt.words, n) || paired(&full, &stmt.words) {
            return None;
        } else {
            let numbers = if setting { &[size][..] } else { &[] };
            let story = gist::Scene { numbers, ..story };
            story.admits(&bare, stmts, stmt, setting)?;
        }
    }
    if clues.is_empty() {
        return None;
    }
    let request = gist::request(&reader(&ASKS), stmts, &asks)?;
    if gist::form(&request)? != Form::Object {
        return None;
    }
    let unfit = [
        "not", "neither", "none", "alpha", "order", "num", "howmany", "same", "both", "arr",
    ];
    let tokens: Vec<&str> = request.split(' ').filter(|t| !t.is_empty()).collect();
    let numbers = tokens.iter().filter_map(|t| t.parse::<usize>().ok());
    if unfit.iter().any(|t| tokens.contains(t)) || numbers.into_iter().any(|k| k != n && k != 1) {
        return None;
    }
    // The category asked for: the one the request names or spells out.
    let mut asked: Vec<usize> = Vec::new();
    for token in &tokens {
        let cat = token
            .strip_prefix('~')
            .or_else(|| {
                token
                    .strip_prefix('#')
                    .and_then(|rest| rest.split('.').next())
            })
            .and_then(text::digit);
        asked.extend(cat);
    }
    let target = match asked.first() {
        Some(cat) if asked.iter().all(|other| other == cat) => *cat,
        None if size == 1 => 0,
        _ => return None,
    };
    // The names must be the keys. Where keys and values are spoken of,
    // each must stand by its own; otherwise names must not follow the
    // category in the statement that asks for the object.
    for part in request.split(" ; ") {
        let mut roles = String::new();
        for token in part.split(' ') {
            let role = match token {
                "keys" => 'K',
                "vals" => 'V',
                "names" | "one" => 'N',
                "obj" => 'O',
                _ if token.starts_with('~') || token.starts_with('#') => 'L',
                _ => continue,
            };
            if !(['L', 'N'].contains(&role) && roles.ends_with(role))
                && !(role == 'O' && roles.contains('O'))
            {
                roles.push(role);
            }
        }
        let keyed = roles.contains('K') || roles.contains('V');
        // What follows the word "object" says how it is laid out.
        let laid = roles.split_once('O').map_or("", |(_, after)| after);
        let roles = roles.replace('O', "");
        let fine = if keyed {
            re!(r"^[NL]*?(?:NK|KN)(?:VN?L|N?LV|V)?$").is_match(&roles)
                || re!(r"^(?:VN?L|N?LV)(?:NK|KN)$").is_match(&roles)
        } else {
            !(laid.starts_with('L') && laid.contains('N'))
        };
        if !fine {
            return None;
        }
    }
    let chosen = world::decide(n, size, &clues, |w| {
        (0..n)
            .map(|p| w.value(target, p))
            .collect::<Option<Vec<_>>>()
    })?;
    let mut object = crate::harness::ordered::Object::new();
    for (person, value) in people.iter().zip(chosen) {
        object.insert(
            person.clone(),
            shown.get(target)?.get(value)?.clone().into(),
        );
    }
    Some(object.to_string())
}
